use nero_core::models::{ActorContext, AiProviderConfig};
use nero_core::tools::{execute_tool, list_tools, openai_tool_definitions};
use nero_core::LedgerEngine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String, // user, assistant
    pub content: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatRequest {
    pub messages: Vec<ChatMessage>,
    pub provider_id: Option<String>,
    pub thread_id: Option<String>,
    #[serde(default)]
    pub auto_execute: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptOcrRequest {
    pub image_base64: String,
    #[serde(default = "default_mime")]
    pub mime_type: String,
    pub provider_id: Option<String>,
}
fn default_mime() -> String {
    "image/jpeg".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiptOcrResult {
    pub ok: bool,
    pub kind: String,
    pub amount: Option<f64>,
    pub currency: String,
    pub title: String,
    pub merchant: Option<String>,
    pub jalali_date: Option<String>,
    pub matched_account_id: Option<String>,
    pub matched_category_id: Option<String>,
    pub notes: Option<String>,
    pub model_used: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolTraceItem {
    pub tool_name: String,
    pub arguments: Value,
    pub result_preview: Value,
    pub success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatResponse {
    pub reply: String,
    pub model: String,
    pub provider_name: String,
    pub used_fallback: bool,
    pub tool_traces: Vec<ToolTraceItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderTestResult {
    pub ok: bool,
    pub message: String,
    pub models: Vec<String>,
}

fn system_prompt(engine: &LedgerEngine) -> String {
    let overview = engine.get_overview().ok();
    let date_info = overview
        .as_ref()
        .map(|o| format!("امروز {} ({} ماه) است.", o.current_jalali_date, o.current_month_name))
        .unwrap_or_default();

    format!(
        "تو «نِرو»، دستیار هوشمند حسابداری شخصی و فریلنسری داخل برنامه «نِرو حساب (Nero Hesab)» هستی.
{}
قوانین پاسخ‌گویی:
1. همیشه به زبان فارسی روان، دقیق، صمیمی و حرفه‌ای پاسخ بده (مگر کاربر انگلیسی بنویسد).
2. برای هر سوال درباره موجودی، تراکنش‌ها، بودجه، پروژه‌ها، کارفرمایان، فاکتورها یا بدهی‌ها، حتماً از ابزارهای (Tools) در اختیار خود استفاده کن و هرگز اعداد را حدس نزن.
3. پیش از ثبت تراکنش یا عملیات نوشتنی، اگر شناسه حساب (account_id) یا دسته‌بندی (category_id) را نمی‌دانی، ابتدا list_accounts و list_categories را صدا بزن.
4. مبالغ تومانی را خوانا با جداکننده سه‌رقمی بنویس (مثلاً ۱۵٬۴۰۰٬۰۰۰ تومان).
5. اگر اقدامی به دلیل سیاست امنیتی در «صف تایید انسان (Proposal Queue)» قرار گرفت، به کاربر اطلاع بده که پیشنهاد آماده تایید است.
6. پاسخ‌هایت منظم، خلاصه و دارای بینش مالی کاربردی برای یک فریلنسر باشد.",
        date_info
    )
}

pub async fn chat_with_copilot(
    engine: &LedgerEngine,
    req: ChatRequest,
) -> Result<ChatResponse, String> {
    let settings = engine.get_settings().unwrap_or_default();
    let policy = if req.auto_execute {
        nero_core::AgentPolicy::AutoUnderLimit
    } else {
        settings.default_agent_policy
    };
    let actor = ActorContext::ai_copilot(policy, settings.default_agent_auto_limit_irt);

    let providers = engine.list_ai_providers().unwrap_or_default();
    let provider = if let Some(ref pid) = req.provider_id {
        providers.into_iter().find(|p| &p.id == pid)
    } else {
        engine.get_default_ai_provider().ok().flatten()
    };

    if let Some(cfg) = provider {
        // Attempt real provider call; if unreachable or missing API key for cloud providers, gracefully fall back to offline smart assistant!
        let needs_key = !matches!(cfg.provider_type.as_str(), "ollama" | "lm_studio");
        if needs_key && cfg.api_key.as_deref().unwrap_or("").trim().is_empty() {
            return Ok(offline_smart_reply(
                engine,
                &actor,
                &req.messages,
                Some(format!(
                    "کلید API برای سرویس «{}» هنوز وارد نشده است؛ در حالت آفلاین هوشمند پاسخ دادم. برای اتصال کامل LLM به تنظیمات بروید.",
                    cfg.name
                )),
            ));
        }

        let res = match cfg.provider_type.as_str() {
            "anthropic" => run_anthropic_loop(engine, &actor, &cfg, &req.messages).await,
            "gemini" => run_gemini_loop(engine, &actor, &cfg, &req.messages).await,
            _ => run_openai_compat_loop(engine, &actor, &cfg, &req.messages).await,
        };

        match res {
            Ok(resp) => return Ok(resp),
            Err(err) => {
                tracing::warn!("AI provider '{}' failed ({}), falling back to offline engine", cfg.name, err);
                return Ok(offline_smart_reply(
                    engine,
                    &actor,
                    &req.messages,
                    Some(format!(
                        "اتصال به «{}» ({}) برقرار نشد ({}). پاسخ زیر توسط موتور هوشمند آفلاین نِرو تولید شد:",
                        cfg.name, cfg.model, err
                    )),
                ));
            }
        }
    }

    Ok(offline_smart_reply(engine, &actor, &req.messages, None))
}

async fn run_openai_compat_loop(
    engine: &LedgerEngine,
    actor: &ActorContext,
    cfg: &AiProviderConfig,
    history: &[ChatMessage],
) -> Result<ChatResponse, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let mut messages: Vec<Value> = vec![json!({
        "role": "system",
        "content": system_prompt(engine)
    })];
    for m in history.iter().rev().take(20).rev() {
        messages.push(json!({ "role": m.role, "content": m.content }));
    }

    let tools = openai_tool_definitions();
    let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
    let mut traces = Vec::new();

    for _round in 0..6 {
        let mut body = json!({
            "model": cfg.model,
            "messages": messages,
            "temperature": cfg.temperature,
            "max_tokens": cfg.max_tokens,
            "tools": tools,
            "tool_choice": "auto"
        });

        let mut req_builder = client.post(&endpoint).json(&body);
        if let Some(ref key) = cfg.api_key {
            if !key.trim().is_empty() {
                req_builder = req_builder.bearer_auth(key.trim());
            }
        }
        if cfg.provider_type == "openrouter" {
            req_builder = req_builder
                .header("HTTP-Referer", "https://github.com/zarya8096-max/nero-hesab")
                .header("X-Title", "Nero Hesab");
        }

        let resp = req_builder
            .send()
            .await
            .map_err(|e| format!("خطای شبکه: {}", e))?;

        let status = resp.status();
        let data: Value = resp
            .json()
            .await
            .map_err(|e| format!("پاسخ نامعتبر از سرور مدل: {}", e))?;

        if !status.is_success() {
            // Some smaller local models reject `tools`; retry once without tools if 400
            if status.as_u16() == 400 && body.get("tools").is_some() {
                body.as_object_mut().map(|o| {
                    o.remove("tools");
                    o.remove("tool_choice");
                });
                let mut retry_req = client.post(&endpoint).json(&body);
                if let Some(ref key) = cfg.api_key {
                    if !key.trim().is_empty() {
                        retry_req = retry_req.bearer_auth(key.trim());
                    }
                }
                let retry_resp = retry_req.send().await.map_err(|e| e.to_string())?;
                if retry_resp.status().is_success() {
                    let retry_data: Value = retry_resp.json().await.map_err(|e| e.to_string())?;
                    let content = retry_data["choices"][0]["message"]["content"]
                        .as_str()
                        .unwrap_or("پاسخی دریافت نشد.")
                        .to_string();
                    return Ok(ChatResponse {
                        reply: content,
                        model: cfg.model.clone(),
                        provider_name: cfg.name.clone(),
                        used_fallback: false,
                        tool_traces: traces,
                    });
                }
            }
            let err_msg = data["error"]["message"]
                .as_str()
                .map(String::from)
                .unwrap_or_else(|| format!("HTTP {}", status));
            return Err(err_msg);
        }

        let msg = &data["choices"][0]["message"];
        if let Some(tool_calls) = msg["tool_calls"].as_array() {
            if !tool_calls.is_empty() {
                messages.push(msg.clone());
                for tc in tool_calls {
                    let call_id = tc["id"].as_str().unwrap_or("call_1");
                    let fn_name = tc["function"]["name"].as_str().unwrap_or("");
                    let args_str = tc["function"]["arguments"].as_str().unwrap_or("{}");
                    let args: Value = serde_json::from_str(args_str).unwrap_or_else(|_| json!({}));

                    let (ok, result_val) = match execute_tool(engine, actor, fn_name, args.clone()) {
                        Ok(v) => (true, v),
                        Err(e) => (false, json!({ "error": e.to_string() })),
                    };

                    traces.push(ToolTraceItem {
                        tool_name: fn_name.to_string(),
                        arguments: args,
                        result_preview: result_val.clone(),
                        success: ok,
                    });

                    messages.push(json!({
                        "role": "tool",
                        "tool_call_id": call_id,
                        "content": result_val.to_string()
                    }));
                }
                continue;
            }
        }

        let reply = msg["content"]
            .as_str()
            .unwrap_or("عملیات انجام شد.")
            .to_string();
        return Ok(ChatResponse {
            reply,
            model: cfg.model.clone(),
            provider_name: cfg.name.clone(),
            used_fallback: false,
            tool_traces: traces,
        });
    }

    Ok(ChatResponse {
        reply: "عملیات ابزارها کامل شد.".into(),
        model: cfg.model.clone(),
        provider_name: cfg.name.clone(),
        used_fallback: false,
        tool_traces: traces,
    })
}

async fn run_anthropic_loop(
    engine: &LedgerEngine,
    actor: &ActorContext,
    cfg: &AiProviderConfig,
    history: &[ChatMessage],
) -> Result<ChatResponse, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let api_key = cfg.api_key.as_deref().unwrap_or("").trim();
    let endpoint = format!("{}/messages", cfg.base_url.trim_end_matches('/'));

    let tools: Vec<Value> = list_tools()
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "input_schema": t.input_schema
            })
        })
        .collect();

    let mut messages: Vec<Value> = history
        .iter()
        .rev()
        .take(20)
        .rev()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();
    let mut traces = Vec::new();

    for _ in 0..6 {
        let body = json!({
            "model": cfg.model,
            "max_tokens": cfg.max_tokens,
            "system": system_prompt(engine),
            "tools": tools,
            "messages": messages
        });

        let resp = client
            .post(&endpoint)
            .header("x-api-key", api_key)
            .header("anthropic-version", "2023-06-01")
            .json(&body)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !resp.status().is_success() {
            return Err(format!("Anthropic HTTP {}", resp.status()));
        }
        let data: Value = resp.json().await.map_err(|e| e.to_string())?;
        let blocks = data["content"].as_array().cloned().unwrap_or_default();

        let mut tool_results = Vec::new();
        let mut text_parts = Vec::new();

        for b in &blocks {
            match b["type"].as_str() {
                Some("text") => {
                    if let Some(t) = b["text"].as_str() {
                        text_parts.push(t.to_string());
                    }
                }
                Some("tool_use") => {
                    let id = b["id"].as_str().unwrap_or("tu_1");
                    let name = b["name"].as_str().unwrap_or("");
                    let args = b["input"].clone();
                    let (ok, res_val) = match execute_tool(engine, actor, name, args.clone()) {
                        Ok(v) => (true, v),
                        Err(e) => (false, json!({"error": e.to_string()})),
                    };
                    traces.push(ToolTraceItem {
                        tool_name: name.to_string(),
                        arguments: args,
                        result_preview: res_val.clone(),
                        success: ok,
                    });
                    tool_results.push(json!({
                        "type": "tool_result",
                        "tool_use_id": id,
                        "content": res_val.to_string()
                    }));
                }
                _ => {}
            }
        }

        if !tool_results.is_empty() {
            messages.push(json!({ "role": "assistant", "content": blocks }));
            messages.push(json!({ "role": "user", "content": tool_results }));
            continue;
        }

        return Ok(ChatResponse {
            reply: text_parts.join("\n"),
            model: cfg.model.clone(),
            provider_name: cfg.name.clone(),
            used_fallback: false,
            tool_traces: traces,
        });
    }

    Ok(ChatResponse {
        reply: "تحلیل کامل شد.".into(),
        model: cfg.model.clone(),
        provider_name: cfg.name.clone(),
        used_fallback: false,
        tool_traces: traces,
    })
}

async fn run_gemini_loop(
    engine: &LedgerEngine,
    actor: &ActorContext,
    cfg: &AiProviderConfig,
    history: &[ChatMessage],
) -> Result<ChatResponse, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;
    let api_key = cfg.api_key.as_deref().unwrap_or("").trim();
    let endpoint = format!(
        "{}/models/{}:generateContent?key={}",
        cfg.base_url.trim_end_matches('/'),
        cfg.model,
        api_key
    );

    let declarations: Vec<Value> = list_tools()
        .into_iter()
        .map(|t| {
            json!({
                "name": t.name,
                "description": t.description,
                "parameters": t.input_schema
            })
        })
        .collect();

    let mut contents: Vec<Value> = history
        .iter()
        .rev()
        .take(20)
        .rev()
        .map(|m| {
            json!({
                "role": if m.role == "assistant" { "model" } else { "user" },
                "parts": [{ "text": m.content }]
            })
        })
        .collect();

    let mut traces = Vec::new();
    for _ in 0..6 {
        let body = json!({
            "system_instruction": { "parts": [{ "text": system_prompt(engine) }] },
            "contents": contents,
            "tools": [{ "function_declarations": declarations }]
        });

        let resp = client.post(&endpoint).json(&body).send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("Gemini HTTP {}", resp.status()));
        }
        let data: Value = resp.json().await.map_err(|e| e.to_string())?;
        let parts = data["candidates"][0]["content"]["parts"]
            .as_array()
            .cloned()
            .unwrap_or_default();

        let mut fn_responses = Vec::new();
        let mut texts = Vec::new();

        for p in &parts {
            if let Some(t) = p["text"].as_str() {
                texts.push(t.to_string());
            }
            if let Some(fc) = p.get("functionCall") {
                let name = fc["name"].as_str().unwrap_or("");
                let args = fc["args"].clone();
                let (ok, res_val) = match execute_tool(engine, actor, name, args.clone()) {
                    Ok(v) => (true, v),
                    Err(e) => (false, json!({"error": e.to_string()})),
                };
                traces.push(ToolTraceItem {
                    tool_name: name.to_string(),
                    arguments: args,
                    result_preview: res_val.clone(),
                    success: ok,
                });
                fn_responses.push(json!({
                    "functionResponse": {
                        "name": name,
                        "response": { "result": res_val }
                    }
                }));
            }
        }

        if !fn_responses.is_empty() {
            contents.push(json!({ "role": "model", "parts": parts }));
            contents.push(json!({ "role": "user", "parts": fn_responses }));
            continue;
        }

        return Ok(ChatResponse {
            reply: texts.join("\n"),
            model: cfg.model.clone(),
            provider_name: cfg.name.clone(),
            used_fallback: false,
            tool_traces: traces,
        });
    }

    Ok(ChatResponse {
        reply: "پاسخ آماده شد.".into(),
        model: cfg.model.clone(),
        provider_name: cfg.name.clone(),
        used_fallback: false,
        tool_traces: traces,
    })
}

pub async fn test_provider(cfg: &AiProviderConfig) -> ProviderTestResult {
    let client = match reqwest::Client::builder().timeout(Duration::from_secs(8)).build() {
        Ok(c) => c,
        Err(e) => {
            return ProviderTestResult {
                ok: false,
                message: e.to_string(),
                models: vec![],
            }
        }
    };

    // Ollama native model list at /api/tags
    if cfg.provider_type == "ollama" {
        let root = cfg.base_url.trim_end_matches('/').trim_end_matches("/v1");
        let tags_url = format!("{}/api/tags", root);
        match client.get(&tags_url).send().await {
            Ok(resp) if resp.status().is_success() => {
                if let Ok(data) = resp.json::<Value>().await {
                    let models: Vec<String> = data["models"]
                        .as_array()
                        .map(|arr| {
                            arr.iter()
                                .filter_map(|m| m["name"].as_str().map(String::from))
                                .collect()
                        })
                        .unwrap_or_default();
                    return ProviderTestResult {
                        ok: true,
                        message: format!("اتصال به Ollama برقرار شد! {} مدل محلی شناسایی شد.", models.len()),
                        models,
                    };
                }
            }
            Ok(resp) => {
                return ProviderTestResult {
                    ok: false,
                    message: format!("Ollama پاسخ HTTP {} داد", resp.status()),
                    models: vec![],
                }
            }
            Err(_) => {
                return ProviderTestResult {
                    ok: false,
                    message: "سرویس Ollama روی این آدرس در دسترس نیست. مطمئن شوید ollama serve در حال اجراست.".into(),
                    models: vec![],
                }
            }
        }
    }

    // OpenAI-compatible /models check
    let models_url = format!("{}/models", cfg.base_url.trim_end_matches('/'));
    let mut rb = client.get(&models_url);
    if let Some(ref k) = cfg.api_key {
        if !k.trim().is_empty() {
            rb = rb.bearer_auth(k.trim());
        }
    }
    match rb.send().await {
        Ok(resp) if resp.status().is_success() => {
            let models: Vec<String> = resp
                .json::<Value>()
                .await
                .ok()
                .and_then(|d| {
                    d["data"].as_array().map(|arr| {
                        arr.iter()
                            .take(40)
                            .filter_map(|m| m["id"].as_str().map(String::from))
                            .collect()
                    })
                })
                .unwrap_or_default();
            ProviderTestResult {
                ok: true,
                message: format!("اتصال با موفقیت برقرار شد ({} مدل در دسترس).", models.len()),
                models,
            }
        }
        Ok(resp) => ProviderTestResult {
            ok: false,
            message: format!("خطای احراز هویت یا آدرس (HTTP {})", resp.status()),
            models: vec![],
        },
        Err(e) => ProviderTestResult {
            ok: false,
            message: format!("خطای اتصال: {}", e),
            models: vec![],
        },
    }
}

fn fmt_toman(val: f64) -> String {
    let n = val.round() as i64;
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push('٬');
        }
        out.push(ch);
    }
    let formatted: String = out.chars().rev().collect();
    if n < 0 {
        format!("-{} تومان", formatted)
    } else {
        format!("{} تومان", formatted)
    }
}

/// Built-in offline Persian financial copilot so the assistant works immediately even without Ollama/API key!
fn offline_smart_reply(
    engine: &LedgerEngine,
    actor: &ActorContext,
    history: &[ChatMessage],
    notice: Option<String>,
) -> ChatResponse {
    let last_msg = history
        .last()
        .map(|m| m.content.trim())
        .unwrap_or("");
    let lower = last_msg.to_lowercase();
    let mut traces = Vec::new();
    let mut body = String::new();

    if let Some(n) = notice {
        body.push_str(&format!("ℹ️ {}\n\n", n));
    }

    // 1. Check if it looks like a natural-language transaction with an amount
    if let Ok(parsed) = engine.parse_persian(last_msg) {
        if let Some(amt) = parsed.amount {
            if let Some(acc_id) = parsed.matched_account_id.clone() {
                if parsed.kind == "transfer" {
                    if let Some(to_id) = parsed.matched_to_account_id.clone() {
                        let args = json!({
                            "from_account_id": acc_id,
                            "to_account_id": to_id,
                            "amount": amt,
                            "title": parsed.title,
                            "reason": format!("تحلیل جمله فارسی کاربر: «{}»", last_msg)
                        });
                        match execute_tool(engine, actor, "transfer_funds", args.clone()) {
                            Ok(v) => {
                                traces.push(ToolTraceItem {
                                    tool_name: "transfer_funds".into(),
                                    arguments: args,
                                    result_preview: v.clone(),
                                    success: true,
                                });
                                let is_proposed = v["execution_status"] == "proposed";
                                body.push_str(if is_proposed {
                                    "📝 انتقال بین حساب‌ها با موفقیت تحلیل شد و برای حفظ امنیت در **صف تایید انسان** قرار گرفت."
                                } else {
                                    "✅ انتقال بین حساب‌ها با موفقیت ثبت شد!"
                                });
                                return ChatResponse {
                                    reply: body,
                                    model: "nero-offline-nlp".into(),
                                    provider_name: "موتور هوشمند آفلاین نِرو".into(),
                                    used_fallback: true,
                                    tool_traces: traces,
                                };
                            }
                            Err(_) => {}
                        }
                    }
                } else {
                    let args = json!({
                        "kind": parsed.kind,
                        "amount": amt,
                        "account_id": acc_id,
                        "category_id": parsed.matched_category_id,
                        "title": parsed.title,
                        "reason": format!("ثبت سریع از دستیار هوشمند: «{}»", last_msg)
                    });
                    if let Ok(v) = execute_tool(engine, actor, "record_transaction", args.clone()) {
                        traces.push(ToolTraceItem {
                            tool_name: "record_transaction".into(),
                            arguments: args,
                            result_preview: v.clone(),
                            success: true,
                        });
                        let kind_fa = if parsed.kind == "income" { "درآمد" } else { "هزینه" };
                        let is_proposed = v["execution_status"] == "proposed";
                        if is_proposed {
                            body.push_str(&format!(
                                "📝 **{} {}** بابت «{}» در حساب **{}** شناسایی و به **صف تایید اقدامات ایجنت** ارسال شد. می‌توانید از بخش «مرکز ایجنت‌ها» یا نوار بالای داشبورد با یک کلیک تاییدش کنید.",
                                kind_fa,
                                fmt_toman(amt),
                                parsed.title,
                                parsed.account_hint.as_deref().unwrap_or("حساب پیش‌فرض")
                            ));
                        } else {
                            body.push_str(&format!(
                                "✅ **{} {}** بابت «{}» در حساب **{}** با موفقیت ثبت شد!",
                                kind_fa,
                                fmt_toman(amt),
                                parsed.title,
                                parsed.account_hint.as_deref().unwrap_or("حساب پیش‌فرض")
                            ));
                        }
                        return ChatResponse {
                            reply: body,
                            model: "nero-offline-nlp".into(),
                            provider_name: "موتور هوشمند آفلاین نِرو".into(),
                            used_fallback: true,
                            tool_traces: traces,
                        };
                    }
                }
            }
        }
    }

    // 2. Freelance / Projects / Invoices query
    if lower.contains("پروژه") || lower.contains("فاکتور") || lower.contains("کارفرما") || lower.contains("طلب") {
        let projects = engine.list_projects(None).unwrap_or_default();
        let invoices = engine.list_invoices(None).unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "list_projects".into(),
            arguments: json!({}),
            result_preview: json!({ "count": projects.len() }),
            success: true,
        });
        traces.push(ToolTraceItem {
            tool_name: "list_invoices".into(),
            arguments: json!({}),
            result_preview: json!({ "count": invoices.len() }),
            success: true,
        });
        let active: Vec<_> = projects.iter().filter(|p| p.status == "active" || p.status == "review").collect();
        let open_invs: Vec<_> = invoices.iter().filter(|i| i.status != "paid").collect();

        body.push_str(&format!("💼 **وضعیت فریلنسری شما:**\n• پروژه‌های فعال/در حال تحویل: **{} پروژه**\n", active.len()));
        for p in active.iter().take(4) {
            body.push_str(&format!(
                "  - **{}** ({}) — پیشرفت {}٪ | مانده قرارداد: {} {}\n",
                p.title, p.client_name, p.progress, p.remaining_amount as i64, p.currency
            ));
        }
        body.push_str(&format!("\n🧾 **صورتحساب‌های باز ({} مورد):**\n", open_invs.len()));
        for inv in open_invs.iter().take(4) {
            body.push_str(&format!(
                "  - **{}** ({}) — مانده: {} {} | سررسید: {}\n",
                inv.invoice_number, inv.client_name, inv.remaining_amount as i64, inv.currency, inv.jalali_due_date
            ));
        }
    } else if lower.contains("بودجه") {
        let budgets = engine.list_budgets(None).unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "list_budgets".into(),
            arguments: json!({}),
            result_preview: json!({ "count": budgets.len() }),
            success: true,
        });
        body.push_str("📊 **وضعیت بودجه‌های ماه جاری:**\n");
        for b in &budgets {
            let badge = match b.status.as_str() {
                "exceeded" => "🔴 عبور از سقف",
                "warning" => "🟡 نزدیک سقف",
                _ => "🟢 مطلوب",
            };
            body.push_str(&format!(
                "• **{}**: {} از {} ({}٪) — {}\n",
                b.category_name,
                fmt_toman(b.spent_amount),
                fmt_toman(b.limit_amount),
                b.percent_used,
                badge
            ));
        }
    } else {
        // Default: comprehensive financial overview
        if let Ok(ov) = engine.get_overview() {
            traces.push(ToolTraceItem {
                tool_name: "get_financial_overview".into(),
                arguments: json!({}),
                result_preview: json!({
                    "total_net_worth_irt": ov.total_net_worth_irt,
                    "monthly_income_irt": ov.monthly_income_irt,
                    "monthly_expense_irt": ov.monthly_expense_irt,
                    "savings_rate_percent": ov.savings_rate_percent
                }),
                success: true,
            });
            body.push_str(&format!(
                "✨ **خلاصه وضعیت مالی شما ({} — {}):**\n\n• 💰 **کل دارایی خالص:** {} (معادل ~{} دلار)\n• 📈 **درآمد این ماه:** {}\n• 📉 **هزینه این ماه:** {}\n• 🏦 **تراز خالص ماه:** {} (نرخ پس‌انداز: **{}٪**)\n• 💼 **مطالبات باز فریلنسری:** {}\n• 🛡️ **باند مالی (Runway):** حدود **{} ماه**\n• 🤖 **پیشنهادهای منتظر تایید ایجنت:** {} مورد\n\n💡 *می‌توانید همین‌جا به فارسی ساده تراکنش ثبت کنید (مثلاً: «۳۵۰ هزار تومن کافه از بلوبانک») یا از تنظیمات یک مدل محلی Ollama / OpenRouter متصل کنید!*",
                ov.current_month_name,
                ov.current_jalali_date,
                fmt_toman(ov.total_net_worth_irt),
                ov.total_net_worth_usd as i64,
                fmt_toman(ov.monthly_income_irt),
                fmt_toman(ov.monthly_expense_irt),
                fmt_toman(ov.monthly_net_worth_or_net()),
                ov.savings_rate_percent,
                fmt_toman(ov.freelance_outstanding_irt),
                ov.runway_months,
                ov.pending_proposals_count
            ));
        }
    }

    ChatResponse {
        reply: body,
        model: "nero-offline-assistant".into(),
        provider_name: "موتور هوشمند آفلاین نِرو".into(),
        used_fallback: true,
        tool_traces: traces,
    }
}

trait OverviewExt {
    fn monthly_net_worth_or_net(&self) -> f64;
}
impl OverviewExt for nero_core::FinancialOverview {
    fn monthly_net_worth_or_net(&self) -> f64 {
        self.monthly_net_irt
    }
}

/// Vision Receipt / POS Slip / Bank Screenshot OCR powered by Ollama Vision, OpenRouter, OpenAI, Claude, or Gemini!
pub async fn parse_receipt_image(
    engine: &LedgerEngine,
    req: ReceiptOcrRequest,
) -> Result<ReceiptOcrResult, String> {
    let accounts = engine.list_accounts(false).unwrap_or_default();
    let categories = engine.list_categories(None).unwrap_or_default();
    let providers = engine.list_ai_providers().unwrap_or_default();
    let provider = if let Some(ref pid) = req.provider_id {
        providers.into_iter().find(|p| &p.id == pid)
    } else {
        engine.get_default_ai_provider().ok().flatten()
    };

    let Some(cfg) = provider else {
        return Ok(ReceiptOcrResult {
            ok: false,
            kind: "expense".into(),
            amount: None,
            currency: "IRT".into(),
            title: "رسید بانکی".into(),
            merchant: None,
            jalali_date: None,
            matched_account_id: accounts.first().map(|a| a.id.clone()),
            matched_category_id: categories.iter().find(|c| c.kind == "expense").map(|c| c.id.clone()),
            notes: None,
            model_used: "none".into(),
            message: "برای خواندن خودکار عکس رسید، در تنظیمات یک مدل Vision (مثل Ollama qwen2.5vl / gemma3 یا OpenRouter/GPT-4o/Gemini) پیکربندی کنید.".into(),
        });
    };

    let b64_clean = req
        .image_base64
        .split(',')
        .last()
        .unwrap_or(&req.image_base64)
        .trim();
    let data_url = format!("data:{};base64,{}", req.mime_type, b64_clean);

    let acc_list: Vec<String> = accounts.iter().map(|a| format!("{} ({})", a.id, a.name)).collect();
    let cat_list: Vec<String> = categories.iter().map(|c| format!("{} ({})", c.id, c.name)).collect();

    let ocr_prompt = format!(
        "You are an expert Iranian Persian bank receipt, POS slip, and card-to-card screenshot extractor.
Extract the transaction details and return ONLY valid JSON with these keys:
{{
  \"kind\": \"expense\" or \"income\",
  \"amount\": number in Iranian Toman (IMPORTANT: if receipt shows Rial/ریال, divide by 10 to get Toman!),
  \"currency\": \"IRT\" (or \"USD\"/\"USDT\" if foreign currency),
  \"title\": \"short Persian title\",
  \"merchant\": \"shop or recipient name if visible\",
  \"jalali_date\": \"YYYY/MM/DD if visible else null\",
  \"matched_account_id\": \"best matching ID from [{}] or null\",
  \"matched_category_id\": \"best matching ID from [{}] or null\",
  \"notes\": \"card last 4 digits or tracking code if visible\"
}}
Return ONLY raw JSON without markdown fences.",
        acc_list.join(", "),
        cat_list.join(", ")
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| e.to_string())?;

    let raw_text = match cfg.provider_type.as_str() {
        "anthropic" => {
            let endpoint = format!("{}/messages", cfg.base_url.trim_end_matches('/'));
            let body = json!({
                "model": cfg.model,
                "max_tokens": 800,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "image", "source": { "type": "base64", "media_type": req.mime_type, "data": b64_clean } },
                        { "type": "text", "text": ocr_prompt }
                    ]
                }]
            });
            let resp = client
                .post(&endpoint)
                .header("x-api-key", cfg.api_key.as_deref().unwrap_or("").trim())
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
                .map_err(|e| format!("خطای اتصال به Anthropic: {}", e))?;
            if !resp.status().is_success() {
                return Err(format!("Anthropic Vision HTTP {}", resp.status()));
            }
            let d: Value = resp.json().await.map_err(|e| e.to_string())?;
            d["content"][0]["text"].as_str().unwrap_or("{}").to_string()
        }
        "gemini" => {
            let endpoint = format!(
                "{}/models/{}:generateContent?key={}",
                cfg.base_url.trim_end_matches('/'),
                cfg.model,
                cfg.api_key.as_deref().unwrap_or("").trim()
            );
            let body = json!({
                "contents": [{
                    "parts": [
                        { "text": ocr_prompt },
                        { "inline_data": { "mime_type": req.mime_type, "data": b64_clean } }
                    ]
                }]
            });
            let resp = client.post(&endpoint).json(&body).send().await.map_err(|e| e.to_string())?;
            if !resp.status().is_success() {
                return Err(format!("Gemini Vision HTTP {}", resp.status()));
            }
            let d: Value = resp.json().await.map_err(|e| e.to_string())?;
            d["candidates"][0]["content"]["parts"][0]["text"]
                .as_str()
                .unwrap_or("{}")
                .to_string()
        }
        _ => {
            // OpenAI-compatible Vision (Ollama qwen2.5vl/gemma3/llama3.2-vision, LM Studio, OpenRouter, OpenAI, AvalAI)
            let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
            let body = json!({
                "model": cfg.model,
                "temperature": 0.1,
                "max_tokens": 800,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "text", "text": ocr_prompt },
                        { "type": "image_url", "image_url": { "url": data_url } }
                    ]
                }]
            });
            let mut rb = client.post(&endpoint).json(&body);
            if let Some(ref k) = cfg.api_key {
                if !k.trim().is_empty() {
                    rb = rb.bearer_auth(k.trim());
                }
            }
            let resp = rb.send().await.map_err(|e| format!("اتصال به مدل Vision ({}) برقرار نشد: {}", cfg.name, e))?;
            if !resp.status().is_success() {
                return Err(format!("مدل {} پاسخ HTTP {} داد (مطمئن شوید مدل انتخابی از Vision پشتیبانی می‌کند)", cfg.model, resp.status()));
            }
            let d: Value = resp.json().await.map_err(|e| e.to_string())?;
            d["choices"][0]["message"]["content"]
                .as_str()
                .unwrap_or("{}")
                .to_string()
        }
    };

    // Strip optional ```json ... ``` markdown fences
    let json_clean = raw_text
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let parsed: Value = serde_json::from_str(json_clean).unwrap_or_else(|_| json!({}));
    let kind = parsed["kind"].as_str().unwrap_or("expense").to_string();
    let amount = parsed["amount"].as_f64();
    let currency = parsed["currency"].as_str().unwrap_or("IRT").to_string();
    let title = parsed["title"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("تراکنش از تصویر رسید")
        .to_string();

    Ok(ReceiptOcrResult {
        ok: amount.is_some(),
        kind,
        amount,
        currency,
        title,
        merchant: parsed["merchant"].as_str().map(String::from),
        jalali_date: parsed["jalali_date"].as_str().map(String::from),
        matched_account_id: parsed["matched_account_id"]
            .as_str()
            .map(String::from)
            .or_else(|| accounts.iter().find(|a| a.is_default).or(accounts.first()).map(|a| a.id.clone())),
        matched_category_id: parsed["matched_category_id"].as_str().map(String::from),
        notes: parsed["notes"].as_str().map(String::from),
        model_used: format!("{} ({})", cfg.name, cfg.model),
        message: if amount.is_some() {
            "اطلاعات رسید با موفقیت استخراج شد!".into()
        } else {
            "تصویر بررسی شد اما مبلغ دقیقی استخراج نشد؛ می‌توانید دستی اصلاح کنید.".into()
        },
    })
}
