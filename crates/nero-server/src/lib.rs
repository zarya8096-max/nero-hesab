#![recursion_limit = "256"]

pub mod openapi;

use axum::{
    extract::{DefaultBodyLimit, Path, Query, Request, State},
    http::{HeaderMap, HeaderValue, StatusCode},
    middleware::{self, Next},
    response::{
        sse::{Event, KeepAlive, Sse},
        Html, IntoResponse, Response,
    },
    routing::{delete, get, patch, post, put},
    Json, Router,
};
use base64::Engine as _;
use futures::stream::Stream;
use nero_ai::{
    ai_organize_import_batch, chat_with_copilot, extract_transactions_from_image,
    parse_receipt_image, test_provider, ChatRequest, MultiImageExtractRequest, ReceiptOcrRequest,
};
use nero_core::insights::{CashflowForecast, FinancialInsights, ForecastRequest};
use nero_core::models::*;
use nero_core::sms_parser::ParsedSmsItem;
use nero_core::tools::{
    execute_tool, get_prompt_messages, list_prompts_for_edition, list_resources_for_edition,
    list_tools_for_edition, read_resource,
};
use nero_core::{AppEdition, CoreError, LedgerEngine};
use serde::Deserialize;
use serde_json::{json, Value};
use std::convert::Infallible;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::broadcast;
use tokio_stream::{wrappers::BroadcastStream, StreamExt};
use tower_http::compression::CompressionLayer;
use tower_http::cors::{AllowOrigin, Any, CorsLayer};
use tower_http::services::{ServeDir, ServeFile};

#[derive(Clone)]
pub struct AppState {
    pub engine: LedgerEngine,
    pub events_tx: broadcast::Sender<DomainEvent>,
    pub port: u16,
}

pub struct ApiError(pub CoreError);

impl From<CoreError> for ApiError {
    fn from(e: CoreError) -> Self {
        Self(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self.0 {
            CoreError::NotFound(_) => StatusCode::NOT_FOUND,
            CoreError::Validation(_) => StatusCode::BAD_REQUEST,
            CoreError::Forbidden(_) => StatusCode::FORBIDDEN,
            CoreError::Conflict(_) => StatusCode::CONFLICT,
            _ => StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, Json(json!({ "error": self.0.to_string() }))).into_response()
    }
}

type ApiResult<T> = Result<T, ApiError>;

fn extract_actor(headers: &HeaderMap, engine: &LedgerEngine, default_source: &str) -> Result<ActorContext, Response> {
    let raw_key = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.strip_prefix("Bearer ").or_else(|| s.strip_prefix("bearer ")))
        .or_else(|| headers.get("x-api-key").and_then(|v| v.to_str().ok()));

    if let Some(key) = raw_key {
        match engine.authenticate_agent_key(key, default_source) {
            Ok(Some(actor)) => return Ok(actor),
            Ok(None) => {
                return Err((
                    StatusCode::UNAUTHORIZED,
                    Json(json!({ "error": "کلید API نامعتبر است" })),
                )
                    .into_response());
            }
            Err(e) => {
                return Err((
                    StatusCode::FORBIDDEN,
                    Json(json!({ "error": e.to_string() })),
                )
                    .into_response());
            }
        }
    }

    if let Some(agent_name) = headers.get("x-agent-name").and_then(|v| v.to_str().ok()) {
        let settings = engine.get_settings().unwrap_or_default();
        return Ok(ActorContext {
            is_human: false,
            actor_name: agent_name.to_string(),
            source: default_source.to_string(),
            agent_key_id: None,
            policy: settings.default_agent_policy,
            auto_limit_irt: settings.default_agent_auto_limit_irt,
        });
    }

    Ok(ActorContext::human())
}

pub fn build_router(state: AppState, ui_dir: Option<PathBuf>) -> Router {
    let api = Router::new()
        // System, Bootstrap & Analytics
        .route("/health", get(health_handler))
        .route("/openapi.json", get(openapi_handler))
        .route("/bootstrap", get(bootstrap_handler))
        .route("/personal/summary", get(personal_summary_handler))
        .route("/personal/month-comparison", get(month_comparison_handler))
        .route("/personal/split-expense", post(split_expense_handler))
        .route("/personal/budget-50-30-20", post(budget_50_30_20_handler))
        .route("/overview", get(overview_handler))
        .route("/insights", get(insights_handler))
        .route("/forecast", post(forecast_handler))
        .route("/analytics/freelance", get(freelance_analytics_handler))
        .route("/analytics/project-profitability", get(project_profitability_handler))
        .route("/events", get(sse_events_handler))
        // Exchange rates
        .route("/rates", get(list_rates).post(upsert_rate))
        // Accounts
        .route("/accounts", get(list_accounts).post(create_account))
        .route("/accounts/:id", get(get_account).patch(update_account).delete(delete_account))
        // Categories
        .route("/categories", get(list_categories).post(create_category))
        .route("/categories/:id", delete(delete_category))
        // Transactions
        .route("/transactions", get(list_transactions).post(create_transaction))
        .route("/transactions/batch", post(import_transactions_batch))
        .route("/transactions/transfer", post(transfer_funds))
        .route("/transactions/:id", get(get_transaction).patch(update_transaction).delete(delete_transaction))
        .route("/transactions/:id/reconcile", post(toggle_tx_reconciled))
        // v2.0.0 Pro Double-Entry Accounting (GL, Journal, Trial Balance, P&L, Balance Sheet, Reconcile, Period Lock)
        .route("/accounting/gl", get(list_gl_accounts))
        .route("/accounting/journals", get(list_journal_entries).post(create_manual_journal))
        .route("/accounting/trial-balance", get(get_trial_balance))
        .route("/accounting/income-statement", get(get_income_statement))
        .route("/accounting/balance-sheet", get(get_balance_sheet))
        .route("/accounting/cash-flow", get(get_cash_flow))
        .route("/accounting/integrity", get(get_ledger_integrity))
        .route("/accounting/reconciliations", get(list_reconciliations))
        .route("/accounting/reconcile", post(reconcile_account))
        .route("/accounting/fiscal-lock", put(set_fiscal_lock))
        // v3.1.0 Iranian National Accounting Standards (1-43 — Business & Corporate)
        .route("/accounting/iranian-standards", get(get_iranian_standards_compliance))
        .route("/accounting/standards/lcnrv", get(evaluate_inventory_lcnrv).post(post_inventory_lcnrv))
        .route("/accounting/standards/fx-revalue", post(run_fx_revaluation))
        // v2.0.0 Nero Business ERP (POS, Inventory, Stock Card, Parties, Commercial Invoices)
        .route("/business/summary", get(get_business_summary))
        .route("/business/products", get(list_products).post(create_product))
        .route("/business/products/:id", patch(update_product).delete(delete_product))
        .route("/business/stock/adjust", post(adjust_stock))
        .route("/business/stock/movements", get(list_stock_movements))
        .route("/business/parties", get(list_parties).post(create_party))
        .route("/business/parties/:id", delete(delete_party))
        .route("/business/parties/:id/settle", post(settle_party_balance))
        .route("/business/invoices", get(list_business_invoices).post(create_business_invoice))
        .route("/business/invoices/:id/pay", post(pay_business_invoice))
        // v3.0.0 Nero Corporate ERP (Cost Centers, Payroll, Fixed Assets, Petty Cash, Shareholders, Tax & Closing)
        .route("/corporate/summary", get(get_corporate_summary))
        .route("/corporate/cost-centers", get(list_cost_centers).post(create_cost_center))
        .route("/corporate/cost-centers/:id", delete(delete_cost_center))
        .route("/corporate/cost-centers/report", get(get_cost_center_report))
        .route("/corporate/employees", get(list_employees).post(create_employee))
        .route("/corporate/employees/:id", patch(update_employee).delete(delete_employee))
        .route("/corporate/payroll", get(list_payroll_runs).post(run_monthly_payroll))
        .route("/corporate/payroll/:id/pay", post(pay_payroll_run))
        .route("/corporate/assets", get(list_fixed_assets).post(create_fixed_asset))
        .route("/corporate/assets/:id", delete(dispose_fixed_asset))
        .route("/corporate/assets/depreciate", post(run_monthly_depreciation))
        .route("/corporate/petty-cash/funds", get(list_petty_cash_funds).post(create_petty_cash_fund))
        .route("/corporate/petty-cash/funds/:id/replenish", post(replenish_petty_cash))
        .route("/corporate/petty-cash/vouchers", get(list_petty_cash_vouchers).post(create_petty_cash_voucher))
        .route("/corporate/petty-cash/vouchers/:id/review", post(review_petty_cash_voucher))
        .route("/corporate/shareholders", get(list_shareholders).post(create_shareholder))
        .route("/corporate/shareholders/:id", delete(delete_shareholder))
        .route("/corporate/tax/quarterly", get(get_quarterly_tax_report))
        .route("/corporate/export/vat-csv", get(export_quarterly_tax_csv))
        .route("/corporate/closings", get(list_fiscal_closings).post(close_fiscal_year))
        .route("/corporate/standards/severance", post(post_severance_accrual))
        .route("/corporate/standards/tax-provision", post(post_tax_provision))
        .route("/corporate/contracts", get(list_revenue_contracts).post(create_revenue_contract))
        .route("/corporate/contracts/:id/advance", post(receive_contract_advance))
        .route("/corporate/contracts/obligations/:id/satisfy", post(satisfy_contract_obligation))
        .route("/corporate/standards/lease-rou", post(recognize_lease_rou_asset))
        // Persian NLP & Iranian Bank SMS Bulk Parser
        .route("/nlp/parse", post(parse_persian_handler))
        .route("/nlp/parse-sms", post(parse_sms_bulk_handler))
        // Freelance: Clients, Projects, Invoices
        .route("/clients", get(list_clients).post(create_client))
        .route("/projects", get(list_projects).post(create_project))
        .route("/projects/:id", patch(update_project).delete(delete_project))
        .route("/invoices", get(list_invoices).post(create_invoice))
        .route("/invoices/:id", delete(delete_invoice))
        .route("/invoices/:id/pay", post(pay_invoice))
        // Budgets, Goals, Debts, Recurring, Sayad Cheques & Project Milestones
        .route("/budgets", get(list_budgets).post(set_budget))
        .route("/budgets/:id", delete(delete_budget))
        .route("/goals", get(list_goals).post(create_goal))
        .route("/goals/:id", delete(delete_goal))
        .route("/goals/:id/contribute", post(contribute_goal))
        .route("/debts", get(list_debts).post(create_debt))
        .route("/debts/:id", delete(delete_debt))
        .route("/debts/:id/pay", post(pay_debt))
        .route("/recurring", get(list_recurring).post(create_recurring))
        .route("/recurring/:id", delete(delete_recurring))
        .route("/recurring/:id/pay", post(pay_recurring))
        .route("/cheques", get(list_cheques).post(create_cheque))
        .route("/cheques/:id", patch(update_cheque_status).delete(delete_cheque))
        .route("/cheques/:id/clear", post(clear_cheque))
        .route("/milestones", get(list_milestones).post(create_milestone))
        .route("/milestones/:id", patch(update_milestone).delete(delete_milestone))
        .route("/milestones/:id/pay", post(pay_milestone))
        .route("/milestones/:id/create-invoice", post(convert_milestone_to_invoice))
        // Agent Hub: Tools, Proposals, Keys, Webhooks, Audit
        .route("/agent/tools", get(list_agent_tools))
        .route("/agent/execute", post(execute_agent_tool))
        .route("/agent/proposals", get(list_proposals))
        .route("/agent/proposals/:id/approve", post(approve_proposal))
        .route("/agent/proposals/:id/reject", post(reject_proposal))
        .route("/agent/keys", get(list_agent_keys).post(create_agent_key))
        .route("/agent/keys/:id", patch(update_agent_key).delete(delete_agent_key))
        .route("/agent/webhooks", get(list_webhooks).post(create_webhook))
        .route("/agent/webhooks/:id", delete(delete_webhook))
        .route("/audit", get(list_audit_logs))
        // Built-in AI Copilot, Vision OCR, Persistent Threads & Providers
        .route("/ai/chat", post(ai_chat_handler))
        .route("/ai/parse-receipt", post(ai_parse_receipt_handler))
        .route("/ai/threads", get(list_ai_threads).post(create_ai_thread))
        .route("/ai/threads/:id/messages", get(get_ai_thread_messages))
        .route("/ai/threads/:id", delete(delete_ai_thread))
        .route("/ai/providers", get(list_ai_providers).post(save_ai_provider))
        .route("/ai/providers/:id", delete(delete_ai_provider))
        .route("/ai/providers/:id/test", post(test_ai_provider))
        // Settings, Export, Restore & Reset
        .route("/settings", get(get_settings).put(save_settings))
        .route("/export/csv", get(export_csv))
        .route("/export/json", get(export_json))
        .route("/import/restore-json", post(restore_json_backup))
        .route("/workspace/reset", post(reset_workspace))
        // Smart Import & Triage Studio (100+ images, XLSX/CSV/XML/TXT/HTML/JSON/ZIP, AI Organize & Manual Triage)
        .route("/import/batches", get(list_import_batches).post(create_import_batch))
        .route("/import/batches/:id", delete(delete_import_batch))
        .route("/import/batches/:id/items", get(list_import_items).post(add_import_items))
        .route("/import/batches/:id/upload-file", post(upload_file_to_batch))
        .route("/import/batches/:id/extract-image", post(extract_image_to_batch))
        .route("/import/batches/:id/ai-organize", post(ai_organize_batch_handler))
        .route("/import/batches/:id/bulk-edit", post(bulk_edit_import_items))
        .route("/import/batches/:id/commit", post(commit_import_batch))
        .route("/import/items/:id", patch(update_import_item).delete(delete_import_item))
        // v4.0.0 Complete Accounting Workbenches & Local AI Worker v5.0 Bridge
        .route("/accounting/reconcile/auto", post(auto_reconcile_handler))
        .route("/accounting/vat-return", post(compute_vat_return_handler))
        .route("/cheques/rasgiri", post(calculate_check_rasgiri_handler))
        .route("/freelance/tax-art131", get(get_freelance_art131_tax_handler))
        .route("/corporate/standards/lease-schedule", post(calculate_lease_schedule_handler))
        .route("/corporate/standards/impairment", post(test_asset_impairment_handler))
        .route("/personal/portfolio", get(get_personal_portfolio_handler))
        .route("/ai/local-worker/status", get(local_worker_status_handler))
        .route("/ai/local-worker/ingest", post(local_worker_ingest_handler))
        // v4.1.0 Pure-Algorithm Precision Suite (Forensics, Iran Validators, Exact Math, Benefits, Auto-Rules)
        .route("/accounting/forensics", get(get_forensic_audit_handler))
        .route("/validate/iran", post(validate_iran_handler))
        .route("/math/eval", post(eval_math_handler))
        .route("/corporate/payroll/benefits-calc", post(calculate_statutory_benefits_handler))
        .route("/rules", get(list_auto_rules_handler).post(upsert_auto_rule_handler))
        .route("/rules/:id", delete(delete_auto_rule_handler))
        // v4.2.0 Institutional Quantitative Algorithms (Holt Forecast, Pattern Miner, Bayes Classifier, XIRR, Hamilton, Debt Optimizer, ABC/EOQ)
        .route("/analytics/recurring-patterns", get(detect_recurring_patterns_handler))
        .route("/nlp/classify", post(classify_transaction_smart_handler))
        .route("/math/xirr", post(calculate_xirr_handler))
        .route("/math/allocate", post(allocate_exact_handler))
        .route("/debts/optimize", post(optimize_debts_handler))
        .route("/business/inventory/optimization", get(get_inventory_optimization_handler));

    let local_cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin: &HeaderValue, _| {
            let s = origin.to_str().unwrap_or("").to_ascii_lowercase();
            s.starts_with("http://127.0.0.1")
                || s.starts_with("http://localhost")
                || s.starts_with("https://localhost")
                || s.starts_with("tauri://")
                || s.starts_with("http://tauri.localhost")
                || s.starts_with("https://tauri.localhost")
        }))
        .allow_methods(Any)
        .allow_headers(Any);

    let mut router = Router::new()
        .nest("/api/v1", api)
        .route("/mcp", post(mcp_http_handler))
        .route("/docs", get(docs_html_handler))
        .layer(middleware::from_fn(localhost_only_guard))
        .layer(DefaultBodyLimit::max(32 * 1024 * 1024))
        .layer(CompressionLayer::new())
        .layer(local_cors)
        .with_state(state);

    if let Some(dir) = ui_dir {
        if dir.exists() {
            let index = dir.join("index.html");
            router = router.fallback_service(ServeDir::new(dir).not_found_service(ServeFile::new(index)));
        }
    }

    router
}

/// Wire domain events -> SSE broadcast + async Webhook dispatcher
pub fn create_state(engine: LedgerEngine, port: u16) -> AppState {
    let (tx, _) = broadcast::channel::<DomainEvent>(128);
    let tx_clone = tx.clone();
    let engine_for_wh = engine.clone();

    engine.subscribe(Arc::new(move |evt: DomainEvent| {
        let _ = tx_clone.send(evt.clone());
        // Fire matching webhooks asynchronously if inside Tokio runtime
        if let Ok(handle) = tokio::runtime::Handle::try_current() {
            let eng = engine_for_wh.clone();
            handle.spawn(async move {
                dispatch_webhooks(eng, evt).await;
            });
        }
    }));

    AppState {
        engine,
        events_tx: tx,
        port,
    }
}

async fn dispatch_webhooks(engine: LedgerEngine, evt: DomainEvent) {
    let hooks = match engine.list_webhooks() {
        Ok(h) => h,
        Err(_) => return,
    };
    let active: Vec<_> = hooks
        .into_iter()
        .filter(|h| h.is_active && (h.events.is_empty() || h.events.contains(&evt.event_type) || h.events.contains(&"*".to_string())))
        .collect();
    if active.is_empty() {
        return;
    }
    let client = match reqwest::Client::builder().timeout(std::time::Duration::from_secs(5)).build() {
        Ok(c) => c,
        Err(_) => return,
    };
    for hook in active {
        let mut req = client.post(&hook.url).json(&evt);
        if let Some(ref secret) = hook.secret {
            req = req.header("X-Nero-Webhook-Secret", secret);
        }
        let _ = req.send().await;
    }
}

/// Enforces strictly local access on the user's own computer (blocks DNS-rebinding & non-loopback hosts).
async fn localhost_only_guard(req: Request, next: Next) -> Response {
    if let Some(host) = req.headers().get("host").and_then(|v| v.to_str().ok()) {
        let lower = host.trim().to_ascii_lowercase();
        let ok = lower == "127.0.0.1"
            || lower.starts_with("127.0.0.1:")
            || lower == "localhost"
            || lower.starts_with("localhost:")
            || lower == "[::1]"
            || lower.starts_with("[::1]:");
        if !ok {
            return (
                StatusCode::FORBIDDEN,
                Json(json!({ "error": "دسترسی فقط از روی سیستم محلی (127.0.0.1 / localhost) مجاز است" })),
            )
                .into_response();
        }
    }
    next.run(req).await
}

pub async fn start_server(
    engine: LedgerEngine,
    host: &str,
    port: u16,
    ui_dir: Option<PathBuf>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    start_server_with_ready(engine, host, port, ui_dir, None).await
}

pub async fn start_server_with_ready(
    engine: LedgerEngine,
    host: &str,
    port: u16,
    ui_dir: Option<PathBuf>,
    ready_tx: Option<std::sync::mpsc::Sender<Result<u16, String>>>,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    // Security guarantee: local personal accounting & MCP server ALWAYS binds strictly to loopback!
    let safe_host = if host == "127.0.0.1" || host == "::1" || host == "localhost" {
        if host == "localhost" { "127.0.0.1" } else { host }
    } else {
        tracing::warn!("Non-loopback host '{}' ignored — binding strictly to 127.0.0.1 for local-only security", host);
        "127.0.0.1"
    };
    let ed = engine.edition();
    let state = create_state(engine, port);
    let app = build_router(state, ui_dir);
    let addr: SocketAddr = format!("{}:{}", safe_host, port).parse()?;
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => {
            if let Some(tx) = ready_tx {
                let _ = tx.send(Ok(port));
            }
            l
        }
        Err(e) => {
            if let Some(tx) = ready_tx {
                let _ = tx.send(Err(e.to_string()));
            }
            return Err(Box::new(e));
        }
    };
    tracing::info!("{} Local API + MCP Server listening strictly on http://{}", ed.app_name_en(), addr);
    axum::serve(listener, app).await?;
    Ok(())
}

// =========================================================================
// HANDLERS
// =========================================================================

async fn health_handler(State(state): State<AppState>) -> Json<Value> {
    let ed = state.engine.edition();
    Json(json!({
        "status": "ok",
        "app": ed.app_name_en(),
        "app_fa": ed.app_name_fa(),
        "edition": ed.as_str(),
        "edition_info": ed.info(),
        "local_only": true,
        "version": env!("CARGO_PKG_VERSION"),
        "port": state.port,
        "mcp_endpoint": format!("http://127.0.0.1:{}/mcp", state.port),
        "mcp_binary": ed.mcp_binary_name(),
        "openapi_url": format!("http://127.0.0.1:{}/api/v1/openapi.json", state.port),
        "sse_url": format!("http://127.0.0.1:{}/api/v1/events", state.port)
    }))
}

async fn openapi_handler(State(state): State<AppState>) -> Json<Value> {
    Json(openapi::openapi_spec(state.port, state.engine.edition()))
}

async fn docs_html_handler(State(state): State<AppState>) -> Html<String> {
    Html(format!(
        r#"<!doctype html><html lang="fa" dir="rtl"><head><meta charset="utf-8"><title>Nero Hesab API & MCP</title>
        <style>body{{font-family:system-ui,sans-serif;background:#090b10;color:#e2e8f0;max-width:860px;margin:40px auto;padding:24px;line-height:1.7}}
        code{{background:#161b28;padding:3px 8px;border-radius:6px;color:#818cf8}} a{{color:#10b981}}
        .card{{background:#111520;border:1px solid rgba(255,255,255,.08);border-radius:14px;padding:18px;margin:14px 0}}</style></head>
        <body><h1>نِرو حساب — مستندات REST API و MCP</h1>
        <div class="card"><b>OpenAPI 3.1 Spec:</b> <a href="/api/v1/openapi.json"><code>/api/v1/openapi.json</code></a></div>
        <div class="card"><b>MCP Streamable HTTP (JSON-RPC 2.0):</b> <code>POST http://127.0.0.1:{}/mcp</code></div>
        <div class="card"><b>Real-time SSE Stream:</b> <code>GET http://127.0.0.1:{}/api/v1/events</code></div>
        <div class="card"><b>Canonical Agent Tools:</b> <a href="/api/v1/agent/tools"><code>GET /api/v1/agent/tools</code></a></div>
        </body></html>"#,
        state.port, state.port
    ))
}

async fn bootstrap_handler(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(state.engine.get_bootstrap()?))
}

async fn personal_summary_handler(State(state): State<AppState>) -> ApiResult<Json<PersonalSummary>> {
    Ok(Json(state.engine.get_personal_summary()?))
}

async fn month_comparison_handler(State(state): State<AppState>) -> ApiResult<Json<Vec<MonthCategoryComparison>>> {
    Ok(Json(state.engine.get_month_comparison()?))
}

async fn split_expense_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SplitExpenseInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .record_split_expense(body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct BudgetWizardBody {
    monthly_income_irt: f64,
}

async fn budget_50_30_20_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BudgetWizardBody>,
) -> Result<Json<Vec<Budget>>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .apply_50_30_20_budgets(body.monthly_income_irt, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn project_profitability_handler(State(state): State<AppState>) -> ApiResult<Json<Vec<ProjectProfitability>>> {
    Ok(Json(state.engine.get_project_profitability()?))
}

async fn overview_handler(State(state): State<AppState>) -> ApiResult<Json<FinancialOverview>> {
    Ok(Json(state.engine.get_overview()?))
}

async fn insights_handler(State(state): State<AppState>) -> ApiResult<Json<FinancialInsights>> {
    Ok(Json(state.engine.get_insights()?))
}

async fn forecast_handler(
    State(state): State<AppState>,
    Json(body): Json<ForecastRequest>,
) -> ApiResult<Json<CashflowForecast>> {
    Ok(Json(state.engine.simulate_forecast(body)?))
}

async fn freelance_analytics_handler(State(state): State<AppState>) -> ApiResult<Json<FreelanceAnalytics>> {
    Ok(Json(state.engine.get_freelance_analytics()?))
}

async fn sse_events_handler(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.events_tx.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|msg| match msg {
        Ok(evt) => {
            let data = serde_json::to_string(&evt).unwrap_or_default();
            Some(Ok(Event::default().event(evt.event_type).data(data)))
        }
        Err(_) => None,
    });
    Sse::new(stream).keep_alive(KeepAlive::default())
}

#[derive(Deserialize)]
struct UpsertRateBody {
    currency: String,
    rate_to_irt: f64,
    #[serde(default = "default_manual")]
    source: String,
}
fn default_manual() -> String {
    "manual".into()
}

async fn list_rates(State(state): State<AppState>) -> ApiResult<Json<Vec<ExchangeRate>>> {
    Ok(Json(state.engine.list_exchange_rates()?))
}

async fn upsert_rate(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertRateBody>,
) -> Result<Json<ExchangeRate>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .upsert_exchange_rate(&body.currency, body.rate_to_irt, &body.source, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct ArchivedQuery {
    #[serde(default)]
    include_archived: bool,
}

async fn list_accounts(
    State(state): State<AppState>,
    Query(q): Query<ArchivedQuery>,
) -> ApiResult<Json<Vec<Account>>> {
    Ok(Json(state.engine.list_accounts(q.include_archived)?))
}

async fn get_account(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Account>> {
    Ok(Json(state.engine.get_account(&id)?))
}

async fn create_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_account", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn update_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateAccountInput>,
) -> Result<Json<Account>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .update_account(&id, body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .delete_account(&id, &actor)
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct KindQuery {
    kind: Option<String>,
}

async fn list_categories(
    State(state): State<AppState>,
    Query(q): Query<KindQuery>,
) -> ApiResult<Json<Vec<Category>>> {
    Ok(Json(state.engine.list_categories(q.kind.as_deref())?))
}

async fn create_category(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateCategoryInput>,
) -> Result<Json<Category>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .create_category(body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_transactions(
    State(state): State<AppState>,
    Query(filter): Query<TransactionFilter>,
) -> ApiResult<Json<Vec<Transaction>>> {
    Ok(Json(state.engine.list_transactions(filter)?))
}

async fn create_transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "record_transaction", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn transfer_funds(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "transfer_funds", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn get_transaction(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Transaction>> {
    Ok(Json(state.engine.get_transaction(&id)?))
}

async fn update_transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("transaction_id".into(), json!(id));
    }
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "update_transaction", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct BatchImportBody {
    items: Vec<CreateTransactionInput>,
    reason: Option<String>,
}

async fn import_transactions_batch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<BatchImportBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .import_transactions_batch(body.items, &actor, body.reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_transaction(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .delete_transaction(&id, &actor)
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct ParseBody {
    text: String,
}

async fn parse_persian_handler(
    State(state): State<AppState>,
    Json(body): Json<ParseBody>,
) -> ApiResult<Json<ParsedPersianTx>> {
    Ok(Json(state.engine.parse_persian(&body.text)?))
}

async fn parse_sms_bulk_handler(
    State(state): State<AppState>,
    Json(body): Json<ParseBody>,
) -> ApiResult<Json<Vec<ParsedSmsItem>>> {
    Ok(Json(state.engine.parse_bank_sms_bulk(&body.text)?))
}

async fn list_clients(State(state): State<AppState>) -> ApiResult<Json<Vec<Client>>> {
    Ok(Json(state.engine.list_clients()?))
}

async fn create_client(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_client", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct StatusQuery {
    status: Option<String>,
}

async fn list_projects(
    State(state): State<AppState>,
    Query(q): Query<StatusQuery>,
) -> ApiResult<Json<Vec<Project>>> {
    Ok(Json(state.engine.list_projects(q.status.as_deref())?))
}

async fn create_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_project", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn update_project(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateProjectInput>,
) -> Result<Json<Project>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .update_project(&id, body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_invoices(
    State(state): State<AppState>,
    Query(q): Query<StatusQuery>,
) -> ApiResult<Json<Vec<Invoice>>> {
    Ok(Json(state.engine.list_invoices(q.status.as_deref())?))
}

async fn create_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_invoice", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn pay_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("invoice_id".into(), json!(id));
    }
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "mark_invoice_paid", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct MonthQuery {
    jalali_month: Option<String>,
}

async fn list_budgets(
    State(state): State<AppState>,
    Query(q): Query<MonthQuery>,
) -> ApiResult<Json<Vec<Budget>>> {
    Ok(Json(state.engine.list_budgets(q.jalali_month.as_deref())?))
}

async fn set_budget(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "set_budget", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_goals(State(state): State<AppState>) -> ApiResult<Json<Vec<SavingsGoal>>> {
    Ok(Json(state.engine.list_goals()?))
}

async fn create_goal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateGoalInput>,
) -> Result<Json<SavingsGoal>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .create_goal(body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct ContributeBody {
    amount: f64,
}

async fn contribute_goal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ContributeBody>,
) -> Result<Json<SavingsGoal>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .contribute_goal(&id, body.amount, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_debts(State(state): State<AppState>) -> ApiResult<Json<Vec<Debt>>> {
    Ok(Json(state.engine.list_debts()?))
}

async fn create_debt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_debt", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn pay_debt(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("debt_id".into(), json!(id));
    }
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "record_debt_payment", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_recurring(State(state): State<AppState>) -> ApiResult<Json<Vec<RecurringBill>>> {
    Ok(Json(state.engine.list_recurring()?))
}

async fn create_recurring(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateRecurringInput>,
) -> Result<Json<RecurringBill>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .create_recurring(body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct PayRecBody {
    account_id: Option<String>,
}

async fn pay_recurring(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<PayRecBody>>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let acc_override = body.and_then(|b| b.0.account_id);
    state
        .engine
        .pay_recurring(&id, acc_override, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

// =========================================================================
// AGENT HUB & MCP STREAMABLE HTTP
// =========================================================================

async fn list_agent_tools(State(state): State<AppState>) -> Json<Value> {
    let ed = state.engine.edition();
    Json(json!({
        "edition": ed.as_str(),
        "mcp_server_name": ed.mcp_server_name(),
        "tools": list_tools_for_edition(ed),
        "resources": list_resources_for_edition(ed),
        "prompts": list_prompts_for_edition(ed)
    }))
}

#[derive(Deserialize)]
struct ExecuteToolBody {
    tool: String,
    #[serde(default)]
    arguments: Value,
}

async fn execute_agent_tool(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<ExecuteToolBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    execute_tool(&state.engine, &actor, &body.tool, body.arguments)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn list_proposals(
    State(state): State<AppState>,
    Query(q): Query<StatusQuery>,
) -> ApiResult<Json<Vec<AgentProposal>>> {
    Ok(Json(state.engine.list_proposals(q.status.as_deref())?))
}

async fn approve_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> ApiResult<Json<AgentProposal>> {
    let override_payload = body.map(|b| b.0).filter(|v| !v.is_null() && v.as_object().map(|o| !o.is_empty()).unwrap_or(false));
    Ok(Json(state.engine.approve_proposal(&id, override_payload, &ActorContext::human())?))
}

async fn reject_proposal(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<AgentProposal>> {
    Ok(Json(state.engine.reject_proposal(&id, &ActorContext::human())?))
}

async fn list_agent_keys(State(state): State<AppState>) -> ApiResult<Json<Vec<AgentKey>>> {
    Ok(Json(state.engine.list_agent_keys()?))
}

async fn create_agent_key(
    State(state): State<AppState>,
    Json(body): Json<CreateAgentKeyInput>,
) -> ApiResult<Json<AgentKey>> {
    Ok(Json(state.engine.create_agent_key(body, &ActorContext::human())?))
}

#[derive(Deserialize)]
struct UpdateKeyBody {
    policy: AgentPolicy,
    auto_limit_irt: Option<f64>,
    is_active: Option<bool>,
}

async fn update_agent_key(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateKeyBody>,
) -> ApiResult<Json<Value>> {
    state.engine.update_agent_key_policy(&id, body.policy, body.auto_limit_irt, body.is_active, &ActorContext::human())?;
    Ok(Json(json!({ "ok": true })))
}

async fn delete_agent_key(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_agent_key(&id, &ActorContext::human())?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_webhooks(State(state): State<AppState>) -> ApiResult<Json<Vec<WebhookConfig>>> {
    Ok(Json(state.engine.list_webhooks()?))
}

async fn create_webhook(
    State(state): State<AppState>,
    Json(body): Json<CreateWebhookInput>,
) -> ApiResult<Json<WebhookConfig>> {
    Ok(Json(state.engine.create_webhook(body, &ActorContext::human())?))
}

async fn delete_webhook(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_webhook(&id, &ActorContext::human())?;
    Ok(Json(json!({ "ok": true })))
}

#[derive(Deserialize, Default)]
struct LimitQuery {
    limit: Option<usize>,
}

async fn list_audit_logs(
    State(state): State<AppState>,
    Query(q): Query<LimitQuery>,
) -> ApiResult<Json<Vec<AuditLogEntry>>> {
    Ok(Json(state.engine.list_audit_logs(q.limit.unwrap_or(80))?))
}

/// Native MCP Streamable HTTP JSON-RPC 2.0 endpoint (`POST /mcp`)
async fn mcp_http_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Value>,
) -> Result<Json<Value>, Response> {
    let mut actor = extract_actor(&headers, &state.engine, "mcp_agent")?;
    // For MCP HTTP calls without an API key, default to safe agent policy rather than human bypass
    if actor.is_human {
        let settings = state.engine.get_settings().unwrap_or_default();
        actor = ActorContext {
            is_human: false,
            actor_name: headers
                .get("x-agent-name")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("MCP HTTP Agent")
                .to_string(),
            source: "mcp_agent".into(),
            agent_key_id: None,
            policy: settings.default_agent_policy,
            auto_limit_irt: settings.default_agent_auto_limit_irt,
        };
    }

    let method = req.get("method").and_then(|v| v.as_str()).unwrap_or("");
    let id = req.get("id").cloned().unwrap_or(Value::Null);
    let params = req.get("params").cloned().unwrap_or_else(|| json!({}));
    let ed = state.engine.edition();

    let res = match method {
        "initialize" => Ok(json!({
            "protocolVersion": "2024-11-05",
            "capabilities": {
                "tools": { "listChanged": false },
                "resources": { "subscribe": false, "listChanged": false },
                "prompts": { "listChanged": false }
            },
            "serverInfo": { "name": ed.mcp_server_name(), "version": env!("CARGO_PKG_VERSION") }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => {
            let tools: Vec<Value> = list_tools_for_edition(ed)
                .into_iter()
                .map(|t| json!({ "name": t.name, "description": t.description, "inputSchema": t.input_schema }))
                .collect();
            Ok(json!({ "tools": tools }))
        }
        "tools/call" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            let args = params.get("arguments").cloned().unwrap_or_else(|| json!({}));
            match execute_tool(&state.engine, &actor, name, args) {
                Ok(v) => Ok(json!({
                    "content": [{ "type": "text", "text": serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string()) }],
                    "isError": false
                })),
                Err(e) => Ok(json!({
                    "content": [{ "type": "text", "text": format!("Error: {}", e) }],
                    "isError": true
                })),
            }
        }
        "resources/list" => {
            let resources: Vec<Value> = list_resources_for_edition(ed)
                .into_iter()
                .map(|r| json!({ "uri": r.uri, "name": r.name, "description": r.description, "mimeType": r.mime_type }))
                .collect();
            Ok(json!({ "resources": resources }))
        }
        "resources/read" => {
            let uri = params.get("uri").and_then(|v| v.as_str()).unwrap_or("");
            match read_resource(&state.engine, uri) {
                Ok(v) => Ok(json!({
                    "contents": [{ "uri": uri, "mimeType": "application/json", "text": serde_json::to_string_pretty(&v).unwrap_or_else(|_| v.to_string()) }]
                })),
                Err(e) => Err((-32602, e.to_string())),
            }
        }
        "prompts/list" => Ok(json!({ "prompts": list_prompts_for_edition(ed) })),
        "prompts/get" => {
            let name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
            get_prompt_messages(name).map_err(|e| (-32602, e.to_string()))
        }
        other => Err((-32601, format!("Method not found: {}", other))),
    };

    Ok(Json(match res {
        Ok(r) => json!({ "jsonrpc": "2.0", "id": id, "result": r }),
        Err((code, msg)) => json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": msg } }),
    }))
}

// =========================================================================
// AI COPILOT & SETTINGS
// =========================================================================

async fn ai_chat_handler(
    State(state): State<AppState>,
    Json(req): Json<ChatRequest>,
) -> Result<Json<nero_ai::ChatResponse>, (StatusCode, Json<Value>)> {
    let thread_id = req.thread_id.clone();
    let last_user_text = req
        .messages
        .last()
        .filter(|m| m.role == "user")
        .map(|m| m.content.clone());

    let resp = chat_with_copilot(&state.engine, req)
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))?;

    // Persist conversation messages if thread_id provided
    if let Some(ref tid) = thread_id {
        if let Some(ref utext) = last_user_text {
            let _ = state.engine.append_ai_message(tid, "user", utext, None, None, false, &[]);
        }
        let trace_vals: Vec<Value> = resp
            .tool_traces
            .iter()
            .filter_map(|t| serde_json::to_value(t).ok())
            .collect();
        let _ = state.engine.append_ai_message(
            tid,
            "assistant",
            &resp.reply,
            Some(&resp.model),
            Some(&resp.provider_name),
            resp.used_fallback,
            &trace_vals,
        );
    }

    Ok(Json(resp))
}

async fn ai_parse_receipt_handler(
    State(state): State<AppState>,
    Json(req): Json<ReceiptOcrRequest>,
) -> Result<Json<nero_ai::ReceiptOcrResult>, (StatusCode, Json<Value>)> {
    parse_receipt_image(&state.engine, req)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))))
}

#[derive(Deserialize)]
struct CreateThreadBody {
    #[serde(default)]
    title: String,
    provider_id: Option<String>,
}

async fn list_ai_threads(State(state): State<AppState>) -> ApiResult<Json<Vec<AiThread>>> {
    Ok(Json(state.engine.list_ai_threads()?))
}

async fn create_ai_thread(
    State(state): State<AppState>,
    Json(body): Json<CreateThreadBody>,
) -> ApiResult<Json<AiThread>> {
    Ok(Json(state.engine.create_ai_thread(&body.title, body.provider_id)?))
}

async fn get_ai_thread_messages(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<Vec<StoredAiMessage>>> {
    Ok(Json(state.engine.get_ai_thread_messages(&id)?))
}

async fn delete_ai_thread(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_ai_thread(&id)?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_ai_providers(State(state): State<AppState>) -> ApiResult<Json<Vec<AiProviderConfig>>> {
    // Mask full API keys when sending back to UI
    let mut list = state.engine.list_ai_providers()?;
    for p in &mut list {
        if let Some(ref k) = p.api_key {
            if k.len() > 8 {
                p.api_key = Some(format!("{}••••{}", &k[..4], &k[k.len() - 4..]));
            } else if !k.is_empty() {
                p.api_key = Some("••••••".into());
            }
        }
    }
    Ok(Json(list))
}

async fn save_ai_provider(
    State(state): State<AppState>,
    Json(mut body): Json<SaveAiProviderInput>,
) -> ApiResult<Json<AiProviderConfig>> {
    if body.api_key.as_deref().map(|k| k.contains("••••")).unwrap_or(false) {
        body.api_key = None;
    }
    Ok(Json(state.engine.save_ai_provider(body)?))
}

async fn delete_ai_provider(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_ai_provider(&id)?;
    Ok(Json(json!({ "ok": true })))
}

async fn test_ai_provider(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> ApiResult<Json<nero_ai::ProviderTestResult>> {
    let cfg = state
        .engine
        .list_ai_providers()?
        .into_iter()
        .find(|p| p.id == id)
        .ok_or_else(|| CoreError::NotFound("سرویس‌دهنده هوش مصنوعی یافت نشد".into()))?;
    Ok(Json(test_provider(&cfg).await))
}

async fn get_settings(State(state): State<AppState>) -> ApiResult<Json<AppSettings>> {
    Ok(Json(state.engine.get_settings()?))
}

async fn save_settings(
    State(state): State<AppState>,
    Json(body): Json<AppSettings>,
) -> ApiResult<Json<AppSettings>> {
    Ok(Json(state.engine.save_settings(body)?))
}

async fn export_csv(State(state): State<AppState>) -> ApiResult<Response> {
    let csv = state.engine.export_transactions_csv()?;
    Ok((
        [
            ("content-type", "text/csv; charset=utf-8"),
            ("content-disposition", "attachment; filename=\"nero-hesab-transactions.csv\""),
        ],
        csv,
    )
        .into_response())
}

async fn export_json(State(state): State<AppState>) -> ApiResult<Response> {
    let snap = state.engine.export_snapshot_json()?;
    let body = serde_json::to_string_pretty(&snap).unwrap_or_else(|_| "{}".to_string());
    let fname = format!("{}-backup.json", state.engine.edition().mcp_server_name());
    let disp = format!("attachment; filename=\"{}\"", fname);
    Ok((
        [
            ("content-type", "application/json; charset=utf-8".to_string()),
            ("content-disposition", disp),
        ],
        body,
    )
        .into_response())
}

#[derive(Deserialize)]
struct ResetBody {
    #[serde(default)]
    load_demo: bool,
    preset: Option<String>,
    workspace_mode: Option<String>,
}

async fn reset_workspace(
    State(state): State<AppState>,
    Json(body): Json<ResetBody>,
) -> ApiResult<Json<Value>> {
    let preset = body
        .preset
        .unwrap_or_else(|| if body.load_demo { "freelance_demo".into() } else { "empty".into() });
    state.engine.reset_workspace_preset(&preset, body.workspace_mode.as_deref(), &ActorContext::human())?;
    Ok(Json(json!({ "ok": true, "preset": preset })))
}

// =========================================================================
// SMART IMPORT & TRIAGE STUDIO HANDLERS
// =========================================================================

async fn list_import_batches(State(state): State<AppState>) -> ApiResult<Json<Vec<ImportBatch>>> {
    Ok(Json(state.engine.list_import_batches()?))
}

#[derive(Deserialize)]
struct CreateBatchBody {
    #[serde(default)]
    name: String,
    #[serde(default = "default_mixed")]
    source_type: String,
}
fn default_mixed() -> String {
    "mixed".into()
}

async fn create_import_batch(
    State(state): State<AppState>,
    Json(body): Json<CreateBatchBody>,
) -> ApiResult<Json<ImportBatch>> {
    Ok(Json(state.engine.create_import_batch(&body.name, &body.source_type)?))
}

async fn delete_import_batch(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_import_batch(&id)?;
    Ok(Json(json!({ "ok": true })))
}

async fn list_import_items(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Vec<ImportItem>>> {
    Ok(Json(state.engine.list_import_items(&id)?))
}

#[derive(Deserialize)]
struct AddImportItemsBody {
    items: Vec<NewImportItemInput>,
}

async fn add_import_items(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<AddImportItemsBody>,
) -> ApiResult<Json<Vec<ImportItem>>> {
    Ok(Json(state.engine.add_import_items(&id, body.items)?))
}

#[derive(Deserialize)]
struct UploadFileBody {
    filename: String,
    content_base64: String,
}

async fn upload_file_to_batch(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UploadFileBody>,
) -> ApiResult<Json<Value>> {
    let raw_b64 = body
        .content_base64
        .split(',')
        .last()
        .unwrap_or(&body.content_base64)
        .trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw_b64)
        .map_err(|e| CoreError::Validation(format!("فایل Base64 نامعتبر است: {}", e)))?;
    Ok(Json(state.engine.parse_file_into_batch(&id, &body.filename, &bytes)?))
}

async fn extract_image_to_batch(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(req): Json<MultiImageExtractRequest>,
) -> Result<Json<Value>, (StatusCode, Json<Value>)> {
    let extracted = extract_transactions_from_image(&state.engine, req)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(json!({ "error": e }))))?;
    let added = state
        .engine
        .add_import_items(&id, extracted.items)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e.to_string() }))))?;
    Ok(Json(json!({
        "ok": extracted.ok,
        "filename": extracted.filename,
        "model_used": extracted.model_used,
        "message": extracted.message,
        "added_count": added.len(),
        "items": added
    })))
}

#[derive(Deserialize, Default)]
struct AiOrganizeBody {
    provider_id: Option<String>,
}

async fn ai_organize_batch_handler(
    State(state): State<AppState>,
    Path(id): Path<String>,
    body: Option<Json<AiOrganizeBody>>,
) -> Result<Json<nero_ai::AiOrganizeResult>, (StatusCode, Json<Value>)> {
    let pid = body.and_then(|b| b.0.provider_id);
    ai_organize_import_batch(&state.engine, &id, pid)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(json!({ "error": e }))))
}

async fn bulk_edit_import_items(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<BulkEditImportItemsInput>,
) -> ApiResult<Json<Value>> {
    let count = state.engine.bulk_edit_import_items(&id, body)?;
    Ok(Json(json!({ "ok": true, "updated_count": count })))
}

#[derive(Deserialize, Default)]
struct CommitBatchBody {
    item_ids: Option<Vec<String>>,
}

async fn commit_import_batch(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<CommitBatchBody>>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let ids = body.and_then(|b| b.0.item_ids);
    state
        .engine
        .commit_import_batch(&id, ids, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn update_import_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<UpdateImportItemInput>,
) -> ApiResult<Json<ImportItem>> {
    Ok(Json(state.engine.update_import_item(&id, body)?))
}

async fn delete_import_item(State(state): State<AppState>, Path(id): Path<String>) -> ApiResult<Json<Value>> {
    state.engine.delete_import_item(&id)?;
    Ok(Json(json!({ "ok": true })))
}

// =========================================================================
// SAYAD CHEQUES & FREELANCE PROJECT MILESTONES HANDLERS
// =========================================================================

async fn list_cheques(
    State(state): State<AppState>,
    Query(q): Query<StatusQuery>,
) -> ApiResult<Json<Vec<Cheque>>> {
    Ok(Json(state.engine.list_cheques(q.status.as_deref())?))
}

async fn create_cheque(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_cheque", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn clear_cheque(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: Option<Json<Value>>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let mut payload = body.map(|b| b.0).unwrap_or_else(|| json!({}));
    if let Some(obj) = payload.as_object_mut() {
        obj.insert("cheque_id".into(), json!(id));
    }
    let reason = payload.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "clear_cheque", payload, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct UpdateChequeStatusBody {
    status: String,
}

async fn update_cheque_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateChequeStatusBody>,
) -> Result<Json<Cheque>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .update_cheque_status(&id, &body.status, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_cheque(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .delete_cheque(&id, &actor)
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct MilestoneQuery {
    project_id: Option<String>,
}

async fn list_milestones(
    State(state): State<AppState>,
    Query(q): Query<MilestoneQuery>,
) -> ApiResult<Json<Vec<ProjectMilestone>>> {
    Ok(Json(state.engine.list_milestones(q.project_id.as_deref())?))
}

async fn create_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "create_milestone", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn update_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<UpdateMilestoneInput>,
) -> Result<Json<ProjectMilestone>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .update_milestone(&id, body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn pay_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(mut body): Json<Value>,
) -> Result<Json<ActionOutcome>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    if let Some(obj) = body.as_object_mut() {
        obj.insert("milestone_id".into(), json!(id));
    }
    let reason = body.get("reason").and_then(|v| v.as_str()).map(String::from);
    state
        .engine
        .execute_or_propose(&actor, "pay_milestone", body, reason)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_milestone(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .delete_milestone(&id, &actor)
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| ApiError(e).into_response())
}

async fn convert_milestone_to_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Invoice>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .convert_milestone_to_invoice(&id, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_budget(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_budget(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_goal(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_goal(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_debt(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_debt(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_recurring(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_recurring(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_category(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_category(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_project(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_project(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn delete_invoice(State(state): State<AppState>, headers: HeaderMap, Path(id): Path<String>) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_invoice(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn restore_json_backup(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(snapshot): Json<Value>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .restore_snapshot_json(snapshot, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

// --- v2.0.0 Pro Double-Entry Accounting Handlers ---

async fn toggle_tx_reconciled(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Response> {
    let rec = body.get("is_reconciled").and_then(|v| v.as_bool()).unwrap_or(true);
    state.engine.toggle_transaction_reconciled(&id, rec).map(|_| Json(json!({ "ok": true, "is_reconciled": rec }))).map_err(|e| ApiError(e).into_response())
}

async fn list_gl_accounts(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_gl_accounts().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct LimitQ {
    limit: Option<i64>,
    product_id: Option<String>,
    kind: Option<String>,
    account_id: Option<String>,
    query: Option<String>,
    low_stock_only: Option<bool>,
    from_date: Option<String>,
    to_date: Option<String>,
}

async fn list_journal_entries(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_journal_entries(q.limit.unwrap_or(100)).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_manual_journal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateJournalEntryInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_manual_journal_entry(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn get_trial_balance(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_trial_balance().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn get_income_statement(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.get_income_statement(q.from_date.as_deref(), q.to_date.as_deref()).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn get_balance_sheet(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_balance_sheet().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn get_ledger_integrity(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_ledger_integrity().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_reconciliations(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_reconciliations(q.account_id.as_deref()).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn reconcile_account(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<ReconcileAccountInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.reconcile_account(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn set_fiscal_lock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<Value>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let lock_date = body.get("fiscal_lock_date").and_then(|v| v.as_str()).map(String::from);
    state.engine.set_fiscal_lock_date(lock_date, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

// --- v2.0.0 Nero Business ERP Handlers ---

async fn get_business_summary(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_business_summary().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_products(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_products(q.query.as_deref(), q.low_stock_only.unwrap_or(false)).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateProductInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_product(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn update_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<UpdateProductInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.update_product(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn delete_product(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_product(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn adjust_stock(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AdjustStockInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.adjust_stock(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_stock_movements(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_stock_movements(q.product_id.as_deref(), q.limit.unwrap_or(100)).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_parties(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_parties(q.kind.as_deref()).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreatePartyInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_party(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn delete_party(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_party(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn settle_party_balance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SettlePartyInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.settle_party_balance(&id, input, &actor).map(Json).map_err(|e| ApiError(e).into_response())
}

async fn list_business_invoices(State(state): State<AppState>, Query(q): Query<LimitQ>) -> Result<Json<Value>, Response> {
    state.engine.list_business_invoices(q.kind.as_deref(), q.limit.unwrap_or(100)).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_business_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateBusinessInvoiceInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_business_invoice(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn pay_business_invoice(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<PayBusinessInvoiceInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.pay_business_invoice(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

// =========================================================================
// v3.0.0 CASH FLOW & NERO CORPORATE ERP REST HANDLERS
// =========================================================================

#[derive(Deserialize, Default)]
struct DateRangeQ {
    from_date: Option<String>,
    to_date: Option<String>,
}

async fn get_cash_flow(State(state): State<AppState>, Query(q): Query<DateRangeQ>) -> Result<Json<Value>, Response> {
    state
        .engine
        .get_cash_flow_statement(q.from_date.as_deref(), q.to_date.as_deref())
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn get_corporate_summary(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_corporate_summary().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_cost_centers(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_cost_centers().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_cost_center(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateCostCenterInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_cost_center(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn delete_cost_center(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_cost_center(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct JalaliMonthQ {
    jalali_month: Option<String>,
    include_inactive: Option<bool>,
    fund_id: Option<String>,
}

async fn get_cost_center_report(State(state): State<AppState>, Query(q): Query<JalaliMonthQ>) -> Result<Json<Value>, Response> {
    state
        .engine
        .get_cost_center_report(q.jalali_month.as_deref())
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn list_employees(State(state): State<AppState>, Query(q): Query<JalaliMonthQ>) -> Result<Json<Value>, Response> {
    state
        .engine
        .list_employees(q.include_inactive.unwrap_or(false))
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn create_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateEmployeeInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_employee(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn update_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<UpdateEmployeeInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.update_employee(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn delete_employee(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_employee(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn list_payroll_runs(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_payroll_runs().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn run_monthly_payroll(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RunPayrollInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.run_monthly_payroll(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn pay_payroll_run(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<PayPayrollInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.pay_payroll_run(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_fixed_assets(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_fixed_assets().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_fixed_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateFixedAssetInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_fixed_asset(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn dispose_fixed_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.dispose_fixed_asset(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize, Default)]
struct DepreciateBody {
    jalali_month: Option<String>,
}

async fn run_monthly_depreciation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<DepreciateBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .run_monthly_depreciation(body.jalali_month.as_deref(), &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn list_petty_cash_funds(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_petty_cash_funds().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_petty_cash_fund(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreatePettyCashFundInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_petty_cash_fund(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn replenish_petty_cash(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<ReplenishPettyCashInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.replenish_petty_cash(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn list_petty_cash_vouchers(State(state): State<AppState>, Query(q): Query<JalaliMonthQ>) -> Result<Json<Value>, Response> {
    state.engine.list_petty_cash_vouchers(q.fund_id.as_deref()).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_petty_cash_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreatePettyCashVoucherInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_petty_cash_voucher(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

#[derive(Deserialize)]
struct ReviewVoucherBody {
    approve: bool,
}

async fn review_petty_cash_voucher(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(body): Json<ReviewVoucherBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .review_petty_cash_voucher(&id, body.approve, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn list_shareholders(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_shareholders().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_shareholder(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateShareholderInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_shareholder(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn delete_shareholder(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.delete_shareholder(&id, &actor).map(|_| Json(json!({ "ok": true }))).map_err(|e| ApiError(e).into_response())
}

async fn get_quarterly_tax_report(State(state): State<AppState>, Query(q): Query<DateRangeQ>) -> Result<Json<Value>, Response> {
    state
        .engine
        .get_quarterly_tax_report(q.from_date.as_deref(), q.to_date.as_deref())
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn export_quarterly_tax_csv(State(state): State<AppState>, Query(q): Query<DateRangeQ>) -> ApiResult<Response> {
    let csv = state.engine.export_quarterly_tax_csv(q.from_date.as_deref(), q.to_date.as_deref())?;
    Ok((
        [
            ("content-type", "text/csv; charset=utf-8"),
            ("content-disposition", "attachment; filename=\"nero-corporate-quarterly-vat.csv\""),
        ],
        csv,
    )
        .into_response())
}

async fn list_fiscal_closings(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_fiscal_closings().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn close_fiscal_year(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CloseFiscalYearInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.close_fiscal_year(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

// =========================================================================
// v3.1.0 IRANIAN ACCOUNTING STANDARDS (1-43) ENDPOINTS
// =========================================================================

#[derive(Deserialize, Default)]
struct AsOfDateBody {
    as_of_date: Option<String>,
    entry_date: Option<String>,
}

#[derive(Deserialize, Default)]
struct TaxProvisionBody {
    from_date: Option<String>,
    as_of_date: Option<String>,
    tax_rate_percent: Option<f64>,
}

async fn get_iranian_standards_compliance(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.get_iranian_standards_compliance().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn evaluate_inventory_lcnrv(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.evaluate_inventory_lcnrv().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn post_inventory_lcnrv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AsOfDateBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .post_inventory_lcnrv_adjustment(body.as_of_date.as_deref(), &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn run_fx_revaluation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AsOfDateBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    let dt = body.entry_date.as_deref().or(body.as_of_date.as_deref());
    state
        .engine
        .run_fx_revaluation(dt, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn post_severance_accrual(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<AsOfDateBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .post_severance_accrual(body.as_of_date.as_deref(), &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn post_tax_provision(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<TaxProvisionBody>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .post_corporate_tax_provision(body.from_date.as_deref(), body.as_of_date.as_deref(), body.tax_rate_percent, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn list_revenue_contracts(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state.engine.list_revenue_contracts().map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn create_revenue_contract(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<CreateRevenueContractInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.create_revenue_contract(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn receive_contract_advance(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<ReceiveContractAdvanceInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.receive_contract_advance(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn satisfy_contract_obligation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
    Json(input): Json<SatisfyObligationInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.satisfy_contract_obligation(&id, input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

async fn recognize_lease_rou_asset(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<RecognizeLeaseInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state.engine.recognize_lease_rou_asset(input, &actor).map(|v| Json(json!(v))).map_err(|e| ApiError(e).into_response())
}

// =========================================================================
// v4.0.0 WORKBENCH & NERO LOCAL AI v5.0 BRIDGE HANDLERS
// =========================================================================

#[derive(Deserialize, Default)]
struct TaxArt131Query {
    jalali_year: Option<i32>,
    exemption_irt: Option<f64>,
}

#[derive(Deserialize)]
struct LocalWorkerIngestInput {
    text: String,
    #[serde(default)]
    batch_id: Option<String>,
}

async fn auto_reconcile_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AutoReconcileInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .auto_reconcile_bank_statement(input, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn compute_vat_return_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<VatReturnInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .compute_vat_pro_rata_return(input, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn calculate_check_rasgiri_handler(
    State(state): State<AppState>,
    Json(input): Json<RasGiriInput>,
) -> Result<Json<Value>, Response> {
    state
        .engine
        .calculate_check_rasgiri(input)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn get_freelance_art131_tax_handler(
    State(state): State<AppState>,
    Query(q): Query<TaxArt131Query>,
) -> Result<Json<Value>, Response> {
    state
        .engine
        .estimate_freelance_art131_tax(q.jalali_year, q.exemption_irt)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn calculate_lease_schedule_handler(
    State(state): State<AppState>,
    Json(input): Json<LeaseScheduleInput>,
) -> Result<Json<Value>, Response> {
    state
        .engine
        .calculate_std44_lease_schedule(input)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn test_asset_impairment_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(input): Json<AssetImpairmentInput>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .test_asset_impairment_std32(input, &actor)
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn get_personal_portfolio_handler(State(state): State<AppState>) -> Result<Json<Value>, Response> {
    state
        .engine
        .get_personal_portfolio()
        .map(|v| Json(json!(v)))
        .map_err(|e| ApiError(e).into_response())
}

async fn local_worker_status_handler() -> Json<Value> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_millis(800))
        .build();
    if let Ok(c) = client {
        if let Ok(resp) = c.get("http://127.0.0.1:4790/health").send().await {
            if resp.status().is_success() {
                if let Ok(body) = resp.json::<Value>().await {
                    return Json(json!({
                        "online": true,
                        "endpoint": "http://127.0.0.1:4790",
                        "worker": body
                    }));
                }
            }
        }
    }
    Json(json!({
        "online": false,
        "endpoint": "http://127.0.0.1:4790",
        "fallback": "builtin_parser"
    }))
}

async fn local_worker_ingest_handler(
    State(state): State<AppState>,
    Json(input): Json<LocalWorkerIngestInput>,
) -> Result<Json<Value>, Response> {
    // 1. Try local Nero Local AI v5.0 loopback worker if online
    if let Ok(c) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    {
        let payload = json!({
            "edition": state.engine.edition().as_str(),
            "raw_text": input.text,
            "batch_id": input.batch_id,
        });
        if let Ok(resp) = c
            .post("http://127.0.0.1:4790/v1/worker/ingest-batch")
            .json(&payload)
            .send()
            .await
        {
            if resp.status().is_success() {
                if let Ok(val) = resp.json::<Value>().await {
                    return Ok(Json(json!({
                        "source": "nero-local-ai-v5",
                        "data": val
                    })));
                }
            }
        }
    }

    // 2. Clean instant fallback to built-in offline Persian SMS parser
    let parsed = state
        .engine
        .parse_bank_sms_bulk(&input.text)
        .map_err(|e| ApiError(e).into_response())?;
    Ok(Json(json!({
        "source": "builtin_parser",
        "data": parsed
    })))
}

async fn get_forensic_audit_handler(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.engine.run_forensic_audit()?)))
}

#[derive(Deserialize)]
struct ValidateIranBody {
    #[serde(default = "default_auto_kind")]
    kind: String,
    value: String,
}
fn default_auto_kind() -> String {
    "auto".into()
}

async fn validate_iran_handler(Json(body): Json<ValidateIranBody>) -> Json<Value> {
    Json(json!(nero_core::iran_validators::validate_iranian_identifier(&body.kind, &body.value)))
}

#[derive(Deserialize)]
struct MathEvalBody {
    expr: String,
}

async fn eval_math_handler(Json(body): Json<MathEvalBody>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(nero_core::exact_math::eval_financial_expr(&body.expr)?)))
}

async fn calculate_statutory_benefits_handler(
    Json(body): Json<nero_core::exact_math::StatutoryBenefitsInput>,
) -> ApiResult<Json<Value>> {
    Ok(Json(json!(nero_core::exact_math::calculate_statutory_benefits(body)?)))
}

async fn list_auto_rules_handler(State(state): State<AppState>) -> ApiResult<Json<Vec<AutoRule>>> {
    Ok(Json(state.engine.list_auto_rules()?))
}

async fn upsert_auto_rule_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<UpsertAutoRuleInput>,
) -> Result<Json<AutoRule>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .upsert_auto_rule(body, &actor)
        .map(Json)
        .map_err(|e| ApiError(e).into_response())
}

async fn delete_auto_rule_handler(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Result<Json<Value>, Response> {
    let actor = extract_actor(&headers, &state.engine, "rest_api")?;
    state
        .engine
        .delete_auto_rule(&id, &actor)
        .map(|_| Json(json!({ "ok": true })))
        .map_err(|e| ApiError(e).into_response())
}

async fn detect_recurring_patterns_handler(State(state): State<AppState>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.engine.detect_recurring_patterns()?)))
}

#[derive(Deserialize)]
struct ClassifySmartBody {
    text: String,
    #[serde(default = "default_expense_kind")]
    kind: String,
    amount_irt: Option<f64>,
}
fn default_expense_kind() -> String {
    "expense".into()
}

async fn classify_transaction_smart_handler(
    State(state): State<AppState>,
    Json(body): Json<ClassifySmartBody>,
) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.engine.classify_transaction_smart(
        &body.text,
        &body.kind,
        body.amount_irt
    )?)))
}

#[derive(Deserialize)]
struct XirrBody {
    events: Vec<nero_core::exact_math::CashflowEvent>,
}

async fn calculate_xirr_handler(Json(body): Json<XirrBody>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(nero_core::exact_math::calculate_xirr(&body.events)?)))
}

async fn allocate_exact_handler(
    Json(body): Json<nero_core::exact_math::AllocationInput>,
) -> ApiResult<Json<Value>> {
    Ok(Json(json!(nero_core::exact_math::allocate_exact_irt(body)?)))
}

async fn optimize_debts_handler(
    State(state): State<AppState>,
    Json(body): Json<nero_core::exact_math::DebtOptimizeInput>,
) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.engine.optimize_open_debts(body)?)))
}

#[derive(Deserialize, Default)]
struct InvOptQuery {
    lead_time_days: Option<f64>,
    ordering_cost_irt: Option<f64>,
    holding_cost_pct: Option<f64>,
}

async fn get_inventory_optimization_handler(
    State(state): State<AppState>,
    Query(q): Query<InvOptQuery>,
) -> ApiResult<Json<Value>> {
    Ok(Json(json!(state.engine.get_inventory_optimization(
        q.lead_time_days,
        q.ordering_cost_irt,
        q.holding_cost_pct
    )?)))
}

/// Helper used by standalone edition binaries (`nero-personal-server`, `nero-freelance-server`, `nero-business-server`, `nero-corporate-server`).
pub async fn run_standalone_edition_server(edition: AppEdition) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "nero_server=info,nero_ai=info,info".into()),
        )
        .init();

    let port: u16 = std::env::var("NERO_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or_else(|| edition.default_port());
    let db_path = edition.default_db_path();
    let default_dist = match edition {
        AppEdition::Personal => PathBuf::from("ui/dist-personal"),
        AppEdition::Freelance => PathBuf::from("ui/dist-freelance"),
        AppEdition::Business => PathBuf::from("ui/dist-business"),
        AppEdition::Corporate => PathBuf::from("ui/dist-corporate"),
    };
    let ui_dir = std::env::var("NERO_UI_DIR")
        .map(PathBuf::from)
        .ok()
        .or_else(|| if default_dist.exists() { Some(default_dist) } else { None });

    let engine = LedgerEngine::open_for_edition(&db_path, edition)?;
    tracing::info!("Opened {} database at {:?}", edition.app_name_en(), db_path);

    start_server(engine, "127.0.0.1", port, ui_dir).await
}
