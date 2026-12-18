use nero_core::models::{ActorContext, AiProviderConfig};
use nero_core::tools::{execute_tool, list_tools_for_edition, openai_tool_definitions_for_edition};
use nero_core::{AppEdition, LedgerEngine};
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

    match engine.edition() {
        AppEdition::Personal => format!(
            "تو «نِرو»، دستیار مالی شخصی هوشمند داخل اپلیکیشن «نِرو شخصی (Nero Personal)» هستی.
{}
قوانین پاسخ‌گویی:
1. همیشه به زبان فارسی ساده، صمیمی، آرام و بدون اصطلاحات پیچیده فنی پاسخ بده (مگر کاربر انگلیسی بنویسد).
2. برای هر سوال درباره موجودی، خرج مجاز امروز، تراکنش‌ها، بودجه، چک‌ها، اقساط، قبوض یا اهداف پس‌انداز، حتماً از ابزارهای محلی خودت استفاده کن و هرگز عدد حدس نزن.
3. پیش از ثبت تراکنش، اگر account_id یا category_id را نمی‌دانی ابتدا list_accounts و list_categories را صدا بزن.
4. مبالغ تومانی را خوانا با جداکننده سه‌رقمی بنویس (مثلاً ۲٬۴۵۰٬۰۰۰ تومان).
5. اگر اقدامی به دلیل سیاست امنیتی در صف تایید قرار گرفت، به کاربر اطلاع بده.
6. پیشنهادهایت کاربردی، دلگرم‌کننده و مناسب زندگی روزمره و مدیریت بودجه شخصی/خانواده باشد.",
            date_info
        ),
        AppEdition::Freelance => format!(
            "تو «نِرو»، دستیار هوشمند حسابداری فریلنسری داخل اپلیکیشن «نِرو فریلنس (Nero Freelance)» هستی.
{}
قوانین پاسخ‌گویی:
1. همیشه به زبان فارسی روان، دقیق و حرفه‌ای پاسخ بده (مگر کاربر انگلیسی بنویسد).
2. برای هر سوال درباره موجودی، پروژه‌ها، مایلستون‌ها، کارفرمایان، فاکتورها، سودآوری پروژه‌ها، دفتر روزنامه، تراز آزمایشی، چک‌ها، ارز/تتر یا بودجه، حتماً از ابزارهای محلی خودت استفاده کن و هرگز اعداد را حدس نزن.
3. پیش از ثبت تراکنش یا عملیات نوشتنی، اگر account_id یا category_id را نمی‌دانی ابتدا list_accounts و list_categories را صدا بزن.
4. مبالغ تومانی را خوانا با جداکننده سه‌رقمی بنویس (مثلاً ۱۵٬۴۰۰٬۰۰۰ تومان).
5. اگر اقدامی به دلیل سیاست امنیتی در صف تایید قرار گرفت، به کاربر اطلاع بده.
6. پاسخ‌هایت منظم، خلاصه و دارای بینش مالی کاربردی برای یک فریلنسر حرفه‌ای باشد.",
            date_info
        ),
        AppEdition::Business => format!(
            "تو «نِرو»، دستیار ارشد حسابداری فروشگاهی و مالی داخل اپلیکیشن «نِرو بیزینس (Nero Business)» هستی.
{}
قوانین پاسخ‌گویی:
1. همیشه به زبان فارسی دقیق، حرفه‌ای و تجاری پاسخ بده (مگر کاربر انگلیسی بنویسد).
2. برای هر سوال درباره فروش روزانه/ماهانه، حاشیه سود ناخالص و خالص (P&L)، انبار و ارزیابی اقل بهای تمام‌شده و خالص ارزش فروش (استاندارد ۸)، فاکتورهای خرید و فروش (استاندارد ۴۳)، مالیات بر ارزش افزوده (VAT)، جریان نقدی (استاندارد ۲)، مشتریان و تأمین‌کنندگان، چک‌های صیادی و تراز آزمایشی دوطرفه حتماً از ابزارهای محلی خودت استفاده کن و هرگز عدد حدس نزن.
3. برای تحلیل دقیق سودآوری، تفاوت بین درآمد کل، بهای تمام‌شده کالای فروش‌رفته (COGS)، سود ناخالص و هزینه‌های جاری را شفاف بیان کن.",
            date_info
        ),
        AppEdition::Corporate => format!(
            "تو «نِرو»، دستیار مدیر مالی (CFO Copilot) داخل اپلیکیشن جامع حسابداری شرکتی «نِرو شرکتی (Nero Corporate)» هستی که منطبق با ۴۳ استاندارد حسابداری ایران (سازمان حسابرسی) است.
{}
قوانین پاسخ‌گویی:
1. همیشه به زبان فارسی رسمی، دقیق، تحلیلی و در سطح هیئت‌مدیره و حسابدار رسمی پاسخ بده (مگر کاربر انگلیسی بنویسد).
2. برای هر سوال درباره استانداردهای ۴۳گانه حسابداری ایران (از جمله استاندارد ۴۳ قرارداد با مشتریان / IFRS 15، استاندارد ۱۶ تسعیر ارز، استاندارد ۳۳ ذخیره سنوات خدمت، استاندارد ۳۵ مالیات ۲۵٪ عملکرد و ماده ۱۴۰ قانون تجارت اندوخته قانونی)، لیست حقوق و دستمزد، مراکز هزینه، اموال و استهلاک، تنخواه‌گردان، معاملات فصلی ماده ۱۶۹، جریان وجوه نقد و بستن سال مالی حتماً از ابزارهای محلی خودت استفاده کن و هرگز عدد حدس نزن.
3. هنگام ارائه گزارش، ارقام را با جداکننده سه‌رقمی (تومان) و ساختار منظم مدیریتی نمایش بده.",
            date_info
        ),
    }
}

fn provider_is_local_no_key(cfg: &AiProviderConfig) -> bool {
    matches!(cfg.provider_type.as_str(), "ollama" | "lm_studio" | "nero_local")
        || cfg.id == "ai_nero_local"
        || cfg.base_url.starts_with("http://127.0.0.1")
        || cfg.base_url.starts_with("http://localhost")
        || cfg.base_url.starts_with("https://127.0.0.1")
        || cfg.base_url.starts_with("https://localhost")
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
        let needs_key = !provider_is_local_no_key(&cfg);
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

    let tools = openai_tool_definitions_for_edition(engine.edition());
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

    let tools: Vec<Value> = list_tools_for_edition(engine.edition())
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

    let declarations: Vec<Value> = list_tools_for_edition(engine.edition())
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

    let edition = engine.edition();
    let is_personal = edition == AppEdition::Personal;
    let is_business = edition == AppEdition::Business;
    let is_corporate = edition == AppEdition::Corporate;

    // 2. Pro Accounting: Trial Balance / Balance Sheet / Integrity Audit (ALL 3 APPS!)
    if lower.contains("تراز") || lower.contains("ممیزی") || lower.contains("سلامت دفتر") || lower.contains("دوطرفه") {
        if let (Ok(tb), Ok(bs), Ok(intg)) = (engine.get_trial_balance(), engine.get_balance_sheet(), engine.get_ledger_integrity()) {
            traces.push(ToolTraceItem {
                tool_name: "get_trial_balance".into(),
                arguments: json!({}),
                result_preview: json!({ "is_balanced": tb.is_balanced, "entry_count": tb.entry_count }),
                success: true,
            });
            traces.push(ToolTraceItem {
                tool_name: "get_balance_sheet".into(),
                arguments: json!({}),
                result_preview: json!({ "total_assets_irt": bs.total_assets_irt, "net_equity_irt": bs.net_equity_irt }),
                success: true,
            });
            body.push_str(&format!(
                "📒 **گزارش تراز آزمایشی و ترازنامه رسمی ({}):**\n\n• ✅ **وضعیت تراز دوطرفه:** {} ({} سند | اختلاف: **{}**)\n• ⚖️ **جمع گردش بدهکار / بستانکار:** {}\n• 🏛️ **جمع کل دارایی‌ها:** {}\n• 📉 **جمع کل بدهی‌ها:** {}\n• 💎 **حقوق مالکانه / دارایی خالص:** {}\n• 🛡️ **امتیاز ممیزی سلامت دفتر:** {}/۱۰۰\n",
                tb.as_of_jalali,
                if tb.is_balanced { "۱۰۰٪ تراز و دقیق" } else { "نیاز به بررسی" },
                tb.entry_count,
                fmt_toman(tb.difference_irt),
                fmt_toman(tb.total_debit_irt),
                fmt_toman(bs.total_assets_irt),
                fmt_toman(bs.total_liabilities_irt),
                fmt_toman(bs.net_equity_irt),
                intg.score
            ));
        }
    } else if is_business && (lower.contains("انبار") || lower.contains("کالا") || lower.contains("موجودی") || lower.contains("فروش") || lower.contains("سود") || lower.contains("ارزش افزوده") || lower.contains("مشتری") || lower.contains("تامین")) {
        if let Ok(bs) = engine.get_business_summary() {
            traces.push(ToolTraceItem {
                tool_name: "get_business_summary".into(),
                arguments: json!({}),
                result_preview: json!({ "monthly_sales_irt": bs.monthly_sales_irt, "monthly_net_profit_irt": bs.monthly_net_profit_irt, "low_stock_count": bs.low_stock_count }),
                success: true,
            });
            body.push_str(&format!(
                "🏪 **گزارش مدیریتی فروشگاه و انبار ({} — {}):**\n\n• 🛒 **فروش امروز:** {} ({} فاکتور | سود امروز: **{}**)\n• 💰 **فروش خالص این ماه:** {}\n• 📦 **بهای تمام‌شده (COGS):** {} | **سود ناخالص:** {} ({}٪)\n• 🧾 **هزینه‌های جاری ماه:** {} | **سود خالص:** **{}**\n• 🏛️ **مالیات ارزش افزوده وصولی ماه:** {}\n• 🏭 **ارزش ریالی کل انبار (به بهای خرید):** {} ({} کالا | **{} کالا کم‌موجودی**)\n• 👥 **طلب از مشتریان:** {} | **بدهی به تأمین‌کنندگان:** {}\n",
                bs.month_name,
                bs.jalali_today,
                fmt_toman(bs.today_sales_irt),
                bs.today_invoice_count,
                fmt_toman(bs.today_profit_irt),
                fmt_toman(bs.monthly_sales_irt),
                fmt_toman(bs.monthly_cogs_irt),
                fmt_toman(bs.monthly_gross_profit_irt),
                bs.monthly_gross_margin_percent,
                fmt_toman(bs.monthly_operating_expenses_irt),
                fmt_toman(bs.monthly_net_profit_irt),
                fmt_toman(bs.monthly_vat_collected_irt),
                fmt_toman(bs.total_inventory_cost_irt),
                bs.total_products_count,
                bs.low_stock_count,
                fmt_toman(bs.total_customer_receivables_irt),
                fmt_toman(bs.total_supplier_payables_irt)
            ));
            if !bs.low_stock_products.is_empty() {
                body.push_str("\n⚠️ **کالاهای نیازمند سفارش مجدد:**\n");
                for p in bs.low_stock_products.iter().take(4) {
                    body.push_str(&format!("  - **{}** (موجودی: {} {} | حداقل: {})\n", p.name, p.stock_qty, p.unit, p.min_stock_alert));
                }
            }
        }
    } else if is_corporate && (lower.contains("حقوق") || lower.contains("پرسنل") || lower.contains("مرکز هزینه") || lower.contains("تنخواه") || lower.contains("اموال") || lower.contains("استهلاک") || lower.contains("مالیات") || lower.contains("فصلی") || lower.contains("شرکت") || lower.contains("گزارش")) {
        if let Ok(cs) = engine.get_corporate_summary() {
            traces.push(ToolTraceItem {
                tool_name: "get_corporate_summary".into(),
                arguments: json!({}),
                result_preview: json!({ "monthly_revenue_irt": cs.monthly_revenue_irt, "monthly_net_profit_irt": cs.monthly_net_profit_irt, "active_employees_count": cs.active_employees_count }),
                success: true,
            });
            body.push_str(&format!(
                "🏢 **گزارش جامع مدیر مالی شرکت ({} — {}):**\n\n• 🏦 **نقد و بانک‌ها:** {} | **تنخواه‌گردان:** {}\n• 🏭 **ارزش دفتری اموال و دارایی‌های ثابت:** {}\n• 👥 **پرسنل فعال:** {} نفر | **برآورد کل هزینه حقوق و بیمه ماهانه:** {}\n• 📈 **درآمد ماه جاری:** {} | **کل هزینه‌ها:** {} | **سود خالص:** **{}**\n• 🧾 **اسناد تنخواه منتظر تایید:** {} فقره ({})\n• 🏛️ **خالص مالیات ارزش افزوده پرداختنی:** {}\n• 💎 **سرمایه ثبت‌شده سهامداران:** {}\n",
                cs.month_name,
                cs.jalali_today,
                fmt_toman(cs.cash_and_banks_irt),
                fmt_toman(cs.petty_cash_total_irt),
                fmt_toman(cs.fixed_assets_book_value_irt),
                cs.active_employees_count,
                fmt_toman(cs.monthly_payroll_cost_irt),
                fmt_toman(cs.monthly_revenue_irt),
                fmt_toman(cs.monthly_expenses_irt),
                fmt_toman(cs.monthly_net_profit_irt),
                cs.pending_petty_vouchers_count,
                fmt_toman(cs.pending_petty_vouchers_irt),
                fmt_toman(cs.net_vat_payable_irt),
                fmt_toman(cs.total_shareholders_capital_irt)
            ));
            if !cs.cost_center_report.is_empty() {
                body.push_str("\n🎯 **وضعیت بودجه مراکز هزینه در ماه جاری:**\n");
                for cc in cs.cost_center_report.iter().take(5) {
                    body.push_str(&format!(
                        "  - **{} ({})**: هزینه {} از بودجه {} ({}٪)\n",
                        cc.name,
                        cc.code,
                        fmt_toman(cc.total_cost_irt),
                        fmt_toman(cc.monthly_budget_irt),
                        cc.budget_utilization_percent
                    ));
                }
            }
        }
    } else if is_personal && (lower.contains("امروز") || lower.contains("مجاز") || lower.contains("چقدر خرج") || lower.contains("خرج کنم")) {
        if let Ok(ps) = engine.get_personal_summary() {
            traces.push(ToolTraceItem {
                tool_name: "get_personal_daily_summary".into(),
                arguments: json!({}),
                result_preview: json!({
                    "safe_to_spend_today_irt": ps.safe_to_spend_today_irt,
                    "days_remaining": ps.days_remaining,
                    "upcoming_bills_irt": ps.upcoming_bills_irt
                }),
                success: true,
            });
            body.push_str(&format!(
                "🏠 **وضعیت خرج مجاز امروز ({} {}):**\n\n• ✅ **خرج مجاز امروز شما:** **{}**\n• 💸 **خرج امروز تا الان:** {}\n• 📊 **کل خرج این ماه:** {} از سقف {}\n• 📅 **اقساط، قبوض و چک‌های پیش‌رو تا پایان ماه:** {}\n• ⏳ **روزهای باقیمانده ماه:** {} روز\n",
                ps.current_day,
                ps.month_name,
                fmt_toman(ps.safe_to_spend_today_irt),
                fmt_toman(ps.today_spent_irt),
                fmt_toman(ps.monthly_spent_irt),
                fmt_toman(ps.monthly_budget_cap_irt),
                fmt_toman(ps.upcoming_bills_irt),
                ps.days_remaining
            ));
        }
    } else if lower.contains("چک") || lower.contains("صیاد") {
        let cheques = engine.list_cheques(None).unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "list_cheques".into(),
            arguments: json!({}),
            result_preview: json!({ "count": cheques.len() }),
            success: true,
        });
        let pending: Vec<_> = cheques.iter().filter(|c| c.status == "pending").collect();
        body.push_str(&format!("🧾 **وضعیت چک‌های صیادی ({} چک باز):**\n", pending.len()));
        if pending.is_empty() {
            body.push_str("• در حال حاضر هیچ چک بازی در انتظار سررسید نیست.\n");
        } else {
            for c in pending.iter().take(6) {
                let kfa = if c.kind == "receivable" { "دریافتی از" } else { "پرداختی به" };
                body.push_str(&format!(
                    "• **چک {} {}**: {} — سررسید {} ({} روز مانده)\n",
                    kfa, c.party_name, fmt_toman(c.amount), c.jalali_due_date, c.days_until_due
                ));
            }
        }
    } else if edition == AppEdition::Freelance && (lower.contains("سود") || lower.contains("مالیات") || lower.contains("ساعتی")) {
        let prof = engine.get_project_profitability().unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "get_project_profitability".into(),
            arguments: json!({}),
            result_preview: json!({ "count": prof.len() }),
            success: true,
        });
        let total_net: f64 = prof.iter().map(|p| p.net_profit_irt).sum();
        body.push_str(&format!(
            "📈 **گزارش سودآوری پروژه‌ها و ذخیره مالیات:**\n• مجموع سود خالص پروژه‌ها: **{}**\n• پیشنهاد ذخیره ۱۰٪ مالیات/بیمه: **{}**\n\n",
            fmt_toman(total_net),
            fmt_toman((total_net * 0.10).max(0.0))
        ));
        for p in prof.iter().take(5) {
            body.push_str(&format!(
                "• **{}** ({}) — سود خالص: {} (حاشیه سود {}٪)\n",
                p.project_title, p.client_name, fmt_toman(p.net_profit_irt), p.profit_margin_percent
            ));
        }
    } else if edition == AppEdition::Freelance && (lower.contains("پروژه") || lower.contains("فاکتور") || lower.contains("کارفرما") || lower.contains("فاز") || lower.contains("مایلستون")) {
        let projects = engine.list_projects(None).unwrap_or_default();
        let invoices = engine.list_invoices(None).unwrap_or_default();
        let milestones = engine.list_milestones(None).unwrap_or_default();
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
        let open_ms: Vec<_> = milestones.iter().filter(|m| m.status != "paid").collect();

        body.push_str(&format!("💼 **وضعیت فریلنسری شما:**\n• پروژه‌های فعال/در حال تحویل: **{} پروژه**\n", active.len()));
        for p in active.iter().take(4) {
            body.push_str(&format!(
                "  - **{}** ({}) — پیشرفت {}٪ | مانده قرارداد: {} {}\n",
                p.title, p.client_name, p.progress, p.remaining_amount as i64, p.currency
            ));
        }
        if !open_ms.is_empty() {
            body.push_str(&format!("\n📌 **فازها/مایلستون‌های باز ({} مورد):**\n", open_ms.len()));
            for m in open_ms.iter().take(4) {
                body.push_str(&format!("  - **{}** ({}) — {} {}\n", m.title, m.project_title, m.amount as i64, m.currency));
            }
        }
        body.push_str(&format!("\n🧾 **صورتحساب‌های باز ({} مورد):**\n", open_invs.len()));
        for inv in open_invs.iter().take(4) {
            body.push_str(&format!(
                "  - **{}** ({}) — مانده: {} {} | سررسید: {}\n",
                inv.invoice_number, inv.client_name, inv.remaining_amount as i64, inv.currency, inv.jalali_due_date
            ));
        }
    } else if lower.contains("قسط") || lower.contains("بدهی") || lower.contains("طلب") || lower.contains("وام") || lower.contains("قبض") {
        let debts = engine.list_debts().unwrap_or_default();
        let bills = engine.list_recurring().unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "list_debts".into(),
            arguments: json!({}),
            result_preview: json!({ "count": debts.len() }),
            success: true,
        });
        traces.push(ToolTraceItem {
            tool_name: "list_recurring_bills".into(),
            arguments: json!({}),
            result_preview: json!({ "count": bills.len() }),
            success: true,
        });
        let open_debts: Vec<_> = debts.iter().filter(|d| d.status != "settled").collect();
        body.push_str(&format!("📋 **وضعیت بدهی‌ها، طلب‌ها و اقساط ({} مورد باز):**\n", open_debts.len()));
        for d in open_debts.iter().take(5) {
            let kfa = if d.kind == "receivable" { "طلب از" } else { "بدهی/وام به" };
            body.push_str(&format!("• **{} {}** ({}): مانده {}\n", kfa, d.person_name, d.title, fmt_toman(d.remaining_amount)));
        }
        if !bills.is_empty() {
            body.push_str("\n🔁 **اقساط و قبوض ماهانه پیش‌رو:**\n");
            for b in bills.iter().take(5) {
                body.push_str(&format!("• **{}**: {} — سررسید {}\n", b.title, fmt_toman(b.amount), b.jalali_next_due_date));
            }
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
    } else if is_personal && (lower.contains("مقایسه") || lower.contains("ماه قبل") || lower.contains("کجا رفت")) {
        let comp = engine.get_month_comparison().unwrap_or_default();
        traces.push(ToolTraceItem {
            tool_name: "get_month_comparison".into(),
            arguments: json!({}),
            result_preview: json!({ "count": comp.len() }),
            success: true,
        });
        body.push_str("📊 **مقایسه مخارج این ماه شما با ماه قبل:**\n");
        for c in comp.iter().take(6) {
            let arrow = if c.delta_irt > 0.0 { "🔺" } else { "🔻" };
            body.push_str(&format!(
                "• **{}**: این ماه {} (ماه قبل {} | {} {}٪)\n",
                c.category_name, fmt_toman(c.current_month_irt), fmt_toman(c.previous_month_irt), arrow, c.delta_percent
            ));
        }
    } else {
        // Default: edition-tailored comprehensive financial overview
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
            if is_business {
                if let Ok(bs) = engine.get_business_summary() {
                    body.push_str(&format!(
                        "🏪 **خلاصه وضعیت کسب‌وکار و فروشگاه ({} — {}):**\n\n• 🛒 **فروش امروز:** {} ({} فاکتور)\n• 📈 **فروش ماه جاری:** {} | **سود خالص:** **{}**\n• 📦 **ارزش انبار:** {} ({} کالا کم‌موجودی)\n• 💰 **کل نقدینگی و دارایی‌ها:** {}\n• 👥 **طلب از مشتریان:** {} | **بدهی تأمین‌کنندگان:** {}\n\n💡 *می‌توانید درباره وضعیت انبار، سود و زیان (P&L)، تراز آزمایشی، چک‌های صیادی یا ثبت هزینه جاری بپرسید!*",
                        bs.month_name,
                        bs.jalali_today,
                        fmt_toman(bs.today_sales_irt),
                        bs.today_invoice_count,
                        fmt_toman(bs.monthly_sales_irt),
                        fmt_toman(bs.monthly_net_profit_irt),
                        fmt_toman(bs.total_inventory_cost_irt),
                        bs.low_stock_count,
                        fmt_toman(ov.total_net_worth_irt),
                        fmt_toman(bs.total_customer_receivables_irt),
                        fmt_toman(bs.total_supplier_payables_irt)
                    ));
                }
            } else if is_personal {
                let ps_line = engine
                    .get_personal_summary()
                    .map(|ps| format!("\n• ✅ **خرج مجاز امروز:** {}", fmt_toman(ps.safe_to_spend_today_irt)))
                    .unwrap_or_default();
                body.push_str(&format!(
                    "✨ **خلاصه وضعیت مالی شخصی شما ({} — {}):**\n\n• 💰 **کل موجودی و دارایی:** {}{}\n• 📈 **درآمد این ماه:** {}\n• 📉 **خرج این ماه:** {}\n• 🏦 **پس‌انداز خالص ماه:** {} (نرخ پس‌انداز: **{}٪**)\n• 🛡️ **ذخیره امن (Runway):** حدود **{} ماه**\n\n💡 *می‌توانید همین‌جا به فارسی ساده خرج ثبت کنید (مثلاً: «۲۵۰ هزار تومن سوپرمارکت از بلوبانک») یا از من درباره چک‌ها، بودجه و خرج مجاز امروز بپرسید!*",
                    ov.current_month_name,
                    ov.current_jalali_date,
                    fmt_toman(ov.total_net_worth_irt),
                    ps_line,
                    fmt_toman(ov.monthly_income_irt),
                    fmt_toman(ov.monthly_expense_irt),
                    fmt_toman(ov.monthly_net_worth_or_net()),
                    ov.savings_rate_percent,
                    ov.runway_months
                ));
            } else {
                body.push_str(&format!(
                    "✨ **خلاصه وضعیت مالی فریلنسری شما ({} — {}):**\n\n• 💰 **کل دارایی خالص:** {} (معادل ~{} دلار)\n• 📈 **درآمد این ماه:** {}\n• 📉 **هزینه این ماه:** {}\n• 🏦 **تراز خالص ماه:** {} (نرخ پس‌انداز: **{}٪**)\n• 💼 **مطالبات باز فریلنسری:** {}\n• 🛡️ **باند مالی (Runway):** حدود **{} ماه**\n• 🤖 **پیشنهادهای منتظر تایید ایجنت:** {} مورد\n\n💡 *می‌توانید همین‌جا تراکنش ثبت کنید یا درباره پروژه‌ها، مایلستون‌ها، چک‌ها و سودآوری سوال بپرسید!*",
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
    }

    ChatResponse {
        reply: body,
        model: "nero-offline-assistant".into(),
        provider_name: format!("موتور هوشمند آفلاین {}", engine.edition().app_name_fa()),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiImageExtractRequest {
    pub image_base64: String,
    #[serde(default = "default_mime")]
    pub mime_type: String,
    pub filename: Option<String>,
    pub thumbnail_data_url: Option<String>,
    pub provider_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiImageExtractResponse {
    pub ok: bool,
    pub filename: String,
    pub model_used: String,
    pub items: Vec<nero_core::NewImportItemInput>,
    pub message: String,
}

/// Extracts ONE OR MULTIPLE transactions from a single screenshot (e.g. a phone screenshot containing 5 Iranian bank SMS notifications, a POS receipt, or a bank app list).
pub async fn extract_transactions_from_image(
    engine: &LedgerEngine,
    req: MultiImageExtractRequest,
) -> Result<MultiImageExtractResponse, String> {
    let fname = req.filename.clone().unwrap_or_else(|| "screenshot.jpg".into());
    let accounts = engine.list_accounts(false).unwrap_or_default();
    let categories = engine.list_categories(None).unwrap_or_default();
    let providers = engine.list_ai_providers().unwrap_or_default();
    let provider = if let Some(ref pid) = req.provider_id {
        providers.into_iter().find(|p| &p.id == pid)
    } else {
        engine.get_default_ai_provider().ok().flatten()
    };

    let def_acc = accounts
        .iter()
        .find(|a| a.is_default)
        .or_else(|| accounts.first())
        .map(|a| a.id.clone());

    let Some(cfg) = provider else {
        // Still return a clean manual placeholder item with thumbnail so the user can manually fill/organize it!
        return Ok(MultiImageExtractResponse {
            ok: false,
            filename: fname.clone(),
            model_used: "manual".into(),
            items: vec![nero_core::NewImportItemInput {
                kind: "expense".into(),
                amount: 0.0,
                currency: "IRT".into(),
                original_unit: "IRT".into(),
                account_id: def_acc,
                to_account_id: None,
                category_id: categories.iter().find(|c| c.kind == "expense").map(|c| c.id.clone()),
                project_id: None,
                title: format!("سند تصویری: {} (نیاز به ورود دستی یا اتصال مدل Vision)", fname),
                notes: None,
                occurred_at: None,
                source_file: Some(fname.clone()),
                source_preview: req.thumbnail_data_url,
                raw_excerpt: None,
                confidence: 0.2,
            }],
            message: "مدل Vision پیکربندی نشده؛ تصویر به میز مرتب‌سازی دستی اضافه شد.".into(),
        });
    };

    let b64_clean = req.image_base64.split(',').last().unwrap_or(&req.image_base64).trim();
    let data_url = format!("data:{};base64,{}", req.mime_type, b64_clean);
    let acc_list: Vec<String> = accounts.iter().map(|a| format!("{}={}", a.id, a.name)).collect();
    let cat_list: Vec<String> = categories.iter().map(|c| format!("{}={}({})", c.id, c.name, c.kind)).collect();

    let prompt = format!(
        "You are an expert Iranian Persian bank SMS screenshot, POS receipt, and banking app statement extractor.
IMPORTANT: A single screenshot may contain 1 receipt OR MULTIPLE bank SMS / transaction rows (3-10 rows)!
Extract EVERY transaction visible in the image (NEVER include account balance / مانده lines as transactions!).
Convert Iranian Rial (ریال) to Toman (IRT) by dividing by 10!
Return ONLY a valid JSON object:
{{
  \"transactions\": [
    {{
      \"kind\": \"expense\" | \"income\" | \"transfer\",
      \"amount\": number_in_toman_or_currency,
      \"currency\": \"IRT\" | \"USD\" | \"USDT\" | \"EUR\",
      \"original_unit\": \"IRR\" | \"IRT\",
      \"title\": \"clean concise Persian title\",
      \"account_id\": \"best match from [{}] or null\",
      \"category_id\": \"best match from [{}] or null\",
      \"jalali_date\": \"YYYY/MM/DD if visible else null\",
      \"notes\": \"bank name / card last 4 / tracking number if visible\"
    }}
  ]
}}
Return ONLY raw JSON without markdown.",
        acc_list.join(", "),
        cat_list.join(", ")
    );

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(75))
        .build()
        .map_err(|e| e.to_string())?;

    let raw_res: Result<String, String> = match cfg.provider_type.as_str() {
        "anthropic" => {
            let endpoint = format!("{}/messages", cfg.base_url.trim_end_matches('/'));
            let body = json!({
                "model": cfg.model,
                "max_tokens": 1600,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "image", "source": { "type": "base64", "media_type": req.mime_type, "data": b64_clean } },
                        { "type": "text", "text": prompt }
                    ]
                }]
            });
            match client
                .post(&endpoint)
                .header("x-api-key", cfg.api_key.as_deref().unwrap_or("").trim())
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send()
                .await
            {
                Ok(r) if r.status().is_success() => r
                    .json::<Value>()
                    .await
                    .map(|d| d["content"][0]["text"].as_str().unwrap_or("{}").to_string())
                    .map_err(|e| e.to_string()),
                Ok(r) => Err(format!("Anthropic HTTP {}", r.status())),
                Err(e) => Err(e.to_string()),
            }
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
                        { "text": prompt },
                        { "inline_data": { "mime_type": req.mime_type, "data": b64_clean } }
                    ]
                }]
            });
            match client.post(&endpoint).json(&body).send().await {
                Ok(r) if r.status().is_success() => r
                    .json::<Value>()
                    .await
                    .map(|d| d["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("{}").to_string())
                    .map_err(|e| e.to_string()),
                Ok(r) => Err(format!("Gemini HTTP {}", r.status())),
                Err(e) => Err(e.to_string()),
            }
        }
        _ => {
            let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
            let body = json!({
                "model": cfg.model,
                "temperature": 0.1,
                "max_tokens": 1600,
                "messages": [{
                    "role": "user",
                    "content": [
                        { "type": "text", "text": prompt },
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
            match rb.send().await {
                Ok(r) if r.status().is_success() => r
                    .json::<Value>()
                    .await
                    .map(|d| d["choices"][0]["message"]["content"].as_str().unwrap_or("{}").to_string())
                    .map_err(|e| e.to_string()),
                Ok(r) => Err(format!("HTTP {} از {}", r.status(), cfg.model)),
                Err(e) => Err(format!("عدم دسترسی به {}: {}", cfg.name, e)),
            }
        }
    };

    match raw_res {
        Ok(raw_text) => {
            let json_clean = raw_text
                .trim()
                .trim_start_matches("```json")
                .trim_start_matches("```")
                .trim_end_matches("```")
                .trim();
            let parsed: Value = serde_json::from_str(json_clean).unwrap_or_else(|_| json!({}));
            let arr = parsed["transactions"]
                .as_array()
                .cloned()
                .or_else(|| parsed.as_array().cloned())
                .unwrap_or_default();

            let mut out = Vec::new();
            for item in arr {
                let amt = item["amount"].as_f64().unwrap_or(0.0);
                if amt <= 0.0 {
                    continue;
                }
                let kind = item["kind"].as_str().unwrap_or("expense").to_string();
                let cur = item["currency"].as_str().unwrap_or("IRT").to_string();
                let title = item["title"]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("تراکنش استخراج‌شده از عکس")
                    .to_string();
                let acc_id = item["account_id"]
                    .as_str()
                    .filter(|id| accounts.iter().any(|a| a.id == *id))
                    .map(String::from)
                    .or_else(|| def_acc.clone());
                let cat_id = item["category_id"]
                    .as_str()
                    .filter(|id| categories.iter().any(|c| c.id == *id))
                    .map(String::from)
                    .or_else(|| {
                        engine
                            .parse_persian(&title)
                            .ok()
                            .and_then(|p| p.matched_category_id)
                    });

                out.push(nero_core::NewImportItemInput {
                    kind,
                    amount: amt,
                    currency: cur,
                    original_unit: item["original_unit"].as_str().unwrap_or("IRT").to_string(),
                    account_id: acc_id,
                    to_account_id: None,
                    category_id: cat_id,
                    project_id: None,
                    title,
                    notes: item["notes"].as_str().map(String::from),
                    occurred_at: item["jalali_date"].as_str().map(String::from),
                    source_file: Some(fname.clone()),
                    source_preview: req.thumbnail_data_url.clone(),
                    raw_excerpt: Some(format!("Vision OCR ({})", cfg.model)),
                    confidence: 0.9,
                });
            }

            if out.is_empty() {
                out.push(nero_core::NewImportItemInput {
                    kind: "expense".into(),
                    amount: 0.0,
                    currency: "IRT".into(),
                    original_unit: "IRT".into(),
                    account_id: def_acc,
                    to_account_id: None,
                    category_id: None,
                    project_id: None,
                    title: format!("رسید تصویری: {} (مبلغ نیاز به تکمیل دستی)", fname),
                    notes: None,
                    occurred_at: None,
                    source_file: Some(fname.clone()),
                    source_preview: req.thumbnail_data_url,
                    raw_excerpt: None,
                    confidence: 0.3,
                });
            }

            Ok(MultiImageExtractResponse {
                ok: true,
                filename: fname,
                model_used: format!("{} ({})", cfg.name, cfg.model),
                message: format!("{} تراکنش از تصویر استخراج شد.", out.len()),
                items: out,
            })
        }
        Err(err) => {
            // Always stage a clean thumbnail row so user can still manually organize their 100 photos even offline!
            Ok(MultiImageExtractResponse {
                ok: false,
                filename: fname.clone(),
                model_used: format!("{} (fallback)", cfg.name),
                items: vec![nero_core::NewImportItemInput {
                    kind: "expense".into(),
                    amount: 0.0,
                    currency: "IRT".into(),
                    original_unit: "IRT".into(),
                    account_id: def_acc,
                    to_account_id: None,
                    category_id: None,
                    project_id: None,
                    title: format!("تصویر {} (آماده ورود دستی)", fname),
                    notes: Some(format!("مدل Vision در دسترس نبود ({})", err)),
                    occurred_at: None,
                    source_file: Some(fname.clone()),
                    source_preview: req.thumbnail_data_url,
                    raw_excerpt: None,
                    confidence: 0.25,
                }],
                message: format!("اتصال به Vision برقرار نشد ({})؛ تصویر برای مرتب‌سازی دستی روی میز قرار گرفت.", err),
            })
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiOrganizeResult {
    pub updated_count: usize,
    pub used_llm: bool,
    pub model_used: String,
    pub message: String,
}

/// AI Auto-Organizer: cleans titles, classifies categories, matches bank accounts & projects for ALL staged items in a batch!
/// Uses connected LLM (Ollama / OpenRouter / OpenAI / Claude / Gemini) if available, and seamlessly falls back to offline Persian NLP rules!
pub async fn ai_organize_import_batch(
    engine: &LedgerEngine,
    batch_id: &str,
    provider_id: Option<String>,
) -> Result<AiOrganizeResult, String> {
    let items: Vec<nero_core::ImportItem> = engine
        .list_import_items(batch_id)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|i| i.status == "staged")
        .collect();

    if items.is_empty() {
        return Ok(AiOrganizeResult {
            updated_count: 0,
            used_llm: false,
            model_used: "none".into(),
            message: "هیچ ردیف آماده‌ای برای مرتب‌سازی وجود ندارد.".into(),
        });
    }

    let accounts = engine.list_accounts(false).unwrap_or_default();
    let categories = engine.list_categories(None).unwrap_or_default();
    let projects = engine.list_projects(None).unwrap_or_default();

    let providers = engine.list_ai_providers().unwrap_or_default();
    let provider = if let Some(ref pid) = provider_id {
        providers.into_iter().find(|p| &p.id == pid)
    } else {
        engine.get_default_ai_provider().ok().flatten()
    };

    // Attempt LLM batch classification if provider is configured & has key (or local Nero Local AI/Ollama/LM Studio)
    if let Some(cfg) = provider {
        let needs_key = !provider_is_local_no_key(&cfg);
        let has_key = !cfg.api_key.as_deref().unwrap_or("").trim().is_empty();
        if !needs_key || has_key {
            if let Ok(updated) = run_llm_batch_organize(engine, &cfg, &items, &accounts, &categories, &projects).await {
                if updated > 0 {
                    return Ok(AiOrganizeResult {
                        updated_count: updated,
                        used_llm: true,
                        model_used: format!("{} ({})", cfg.name, cfg.model),
                        message: format!("{} ردیف با هوش مصنوعی ({}) مرتب، نام‌گذاری و دسته‌بندی شدند!", updated, cfg.model),
                    });
                }
            }
        }
    }

    // Blazing-fast deterministic offline Persian Smart Organizer fallback!
    let mut updated = 0usize;
    for item in &items {
        let combined = format!(
            "{} {} {}",
            item.title,
            item.notes.as_deref().unwrap_or(""),
            item.raw_excerpt.as_deref().unwrap_or("")
        );
        let parsed = engine.parse_persian(&combined).ok();
        let mut next_title = item.title.clone();
        // Clean noisy banking prefixes
        for noise in ["خرید اینترنتی ", "پرداخت قبض ", "تراکنش ", "برداشت از حساب "] {
            if next_title.starts_with(noise) && next_title.len() > noise.len() + 4 {
                next_title = next_title.trim_start_matches(noise).trim().to_string();
            }
        }

        let matched_cat = parsed
            .as_ref()
            .and_then(|p| p.matched_category_id.clone())
            .filter(|cid| categories.iter().any(|c| &c.id == cid && c.kind == item.kind))
            .or_else(|| item.category_id.clone())
            .or_else(|| categories.iter().find(|c| c.kind == item.kind).map(|c| c.id.clone()));

        let matched_acc = item.account_id.clone().or_else(|| {
            parsed
                .as_ref()
                .and_then(|p| p.matched_account_id.clone())
        });

        // Match freelance project if project title or client name appears in description
        let matched_proj = item.project_id.clone().or_else(|| {
            projects
                .iter()
                .find(|p| combined.contains(&p.client_name) || combined.contains(&p.title))
                .map(|p| p.id.clone())
        });

        if engine
            .update_import_item(
                &item.id,
                nero_core::UpdateImportItemInput {
                    kind: None,
                    amount: None,
                    currency: None,
                    account_id: matched_acc,
                    to_account_id: None,
                    category_id: matched_cat,
                    project_id: matched_proj,
                    title: Some(next_title),
                    notes: None,
                    occurred_at: None,
                    is_selected: None,
                },
            )
            .is_ok()
        {
            updated += 1;
        }
    }

    Ok(AiOrganizeResult {
        updated_count: updated,
        used_llm: false,
        model_used: "nero-offline-organizer".into(),
        message: format!("{} ردیف با موتور هوشمند فارسی آفلاین نِرو دسته‌بندی و مرتب شدند!", updated),
    })
}

async fn run_llm_batch_organize(
    engine: &LedgerEngine,
    cfg: &AiProviderConfig,
    items: &[nero_core::ImportItem],
    accounts: &[nero_core::Account],
    categories: &[nero_core::Category],
    projects: &[nero_core::Project],
) -> Result<usize, String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| e.to_string())?;

    let acc_desc: Vec<String> = accounts.iter().map(|a| format!("{}={}", a.id, a.name)).collect();
    let cat_desc: Vec<String> = categories.iter().map(|c| format!("{}={}({})", c.id, c.name, c.kind)).collect();
    let prj_desc: Vec<String> = projects.iter().map(|p| format!("{}={}({})", p.id, p.title, p.client_name)).collect();

    let mut total_updated = 0usize;
    for chunk in items.chunks(25) {
        let compact: Vec<Value> = chunk
            .iter()
            .map(|i| {
                json!({
                    "id": i.id,
                    "kind": i.kind,
                    "amount": i.amount,
                    "title": i.title,
                    "notes": i.notes,
                    "excerpt": i.raw_excerpt
                })
            })
            .collect();

        let prompt = format!(
            "Clean and organize these Iranian accounting draft transactions.
Accounts: [{}]
Categories: [{}]
Freelance Projects: [{}]

For each item, clean the Persian title (short, human-friendly), pick the best matching category_id, account_id (if clear), project_id (if freelance match), and kind ('income'|'expense'|'transfer').
Return ONLY JSON: {{\"items\": [{{\"id\": \"...\", \"kind\": \"...\", \"title\": \"...\", \"category_id\": \"...\", \"account_id\": \"...\", \"project_id\": null}}]}}

Input:
{}",
            acc_desc.join(", "),
            cat_desc.join(", "),
            prj_desc.join(", "),
            serde_json::to_string(&compact).unwrap_or_default()
        );

        let endpoint = format!("{}/chat/completions", cfg.base_url.trim_end_matches('/'));
        let body = json!({
            "model": cfg.model,
            "temperature": 0.1,
            "max_tokens": 2048,
            "messages": [
                { "role": "system", "content": "You are an expert Persian accounting classifier. Output valid JSON only." },
                { "role": "user", "content": prompt }
            ]
        });

        let mut rb = client.post(&endpoint).json(&body);
        if let Some(ref k) = cfg.api_key {
            if !k.trim().is_empty() {
                rb = rb.bearer_auth(k.trim());
            }
        }
        let resp = rb.send().await.map_err(|e| e.to_string())?;
        if !resp.status().is_success() {
            return Err(format!("HTTP {}", resp.status()));
        }
        let d: Value = resp.json().await.map_err(|e| e.to_string())?;
        let text = d["choices"][0]["message"]["content"].as_str().unwrap_or("{}");
        let clean = text
            .trim()
            .trim_start_matches("```json")
            .trim_start_matches("```")
            .trim_end_matches("```")
            .trim();
        let parsed: Value = serde_json::from_str(clean).map_err(|e| e.to_string())?;
        if let Some(arr) = parsed["items"].as_array() {
            for row in arr {
                let Some(id) = row["id"].as_str() else { continue };
                let cat_id = row["category_id"]
                    .as_str()
                    .filter(|c| categories.iter().any(|x| x.id == *c))
                    .map(String::from);
                let acc_id = row["account_id"]
                    .as_str()
                    .filter(|a| accounts.iter().any(|x| x.id == *a))
                    .map(String::from);
                let prj_id = row["project_id"]
                    .as_str()
                    .filter(|p| projects.iter().any(|x| x.id == *p))
                    .map(String::from);
                let title = row["title"].as_str().filter(|s| !s.trim().is_empty()).map(String::from);
                let kind = row["kind"]
                    .as_str()
                    .filter(|k| matches!(*k, "income" | "expense" | "transfer"))
                    .map(String::from);

                if engine
                    .update_import_item(
                        id,
                        nero_core::UpdateImportItemInput {
                            kind,
                            amount: None,
                            currency: None,
                            account_id: acc_id,
                            to_account_id: None,
                            category_id: cat_id,
                            project_id: prj_id,
                            title,
                            notes: None,
                            occurred_at: None,
                            is_selected: None,
                        },
                    )
                    .is_ok()
                {
                    total_updated += 1;
                }
            }
        }
    }

    Ok(total_updated)
}
