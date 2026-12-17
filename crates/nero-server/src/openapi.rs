use nero_core::AppEdition;
use serde_json::{json, Value};

pub fn openapi_spec(port: u16, edition: AppEdition) -> Value {
    let mut paths = json!({
        "/api/v1/health": { "get": { "summary": "Server health, edition metadata & local-only status", "tags": ["System"] } },
        "/api/v1/bootstrap": { "get": { "summary": "Single-shot compressed bootstrap payload scoped to this edition", "tags": ["System"] } },
        "/api/v1/overview": { "get": { "summary": "Full financial overview, Jalali trend, expense breakdown & runway", "tags": ["Analytics"] } },
        "/api/v1/insights": { "get": { "summary": "Financial Health Score (0-100) & prioritized Persian alerts", "tags": ["Analytics"] } },
        "/api/v1/forecast": { "post": { "summary": "Simulate 1-24 month Jalali cashflow & net worth projection", "tags": ["Analytics"] } },
        "/api/v1/rates": {
            "get": { "summary": "List currency, gold (GOLD18) & coin (COIN) valuation rates to Toman", "tags": ["Accounts"] },
            "post": { "summary": "Update exchange or gold/coin rate", "tags": ["Accounts"] }
        },
        "/api/v1/accounts": {
            "get": { "summary": "List bank cards, cash, gold, savings & FX wallets", "tags": ["Accounts"] },
            "post": { "summary": "Create an account (policy-enforced)", "tags": ["Accounts"] }
        },
        "/api/v1/categories": {
            "get": { "summary": "List income & expense categories", "tags": ["Categories"] },
            "post": { "summary": "Create custom category", "tags": ["Categories"] }
        },
        "/api/v1/categories/{id}": {
            "delete": { "summary": "Delete custom (non-system) category", "tags": ["Categories"] }
        },
        "/api/v1/transactions": {
            "get": { "summary": "List/filter transactions (Jalali month, kind, account, search)", "tags": ["Transactions"] },
            "post": { "summary": "Record income or expense transaction (policy-enforced)", "tags": ["Transactions"] }
        },
        "/api/v1/transactions/batch": { "post": { "summary": "Batch import multiple transactions atomically", "tags": ["Transactions"] } },
        "/api/v1/transactions/{id}": {
            "get": { "summary": "Get single transaction by ID", "tags": ["Transactions"] },
            "patch": { "summary": "Update transaction & atomically adjust account balance", "tags": ["Transactions"] },
            "delete": { "summary": "Delete transaction & reverse balance impact", "tags": ["Transactions"] }
        },
        "/api/v1/transactions/transfer": { "post": { "summary": "Transfer funds between accounts (cross-currency supported)", "tags": ["Transactions"] } },
        "/api/v1/nlp/parse": { "post": { "summary": "Parse natural Persian sentence into structured transaction", "tags": ["AI & NLP"] } },
        "/api/v1/nlp/parse-sms": { "post": { "summary": "Parse bulk Iranian bank SMS messages (auto Rial->Toman)", "tags": ["AI & NLP"] } },
        "/api/v1/ai/parse-receipt": { "post": { "summary": "Vision OCR receipt/POS slip extraction", "tags": ["AI & NLP"] } },
        "/api/v1/ai/chat": { "post": { "summary": "Chat with local/BYOK/offline AI Copilot", "tags": ["AI & NLP"] } },
        "/api/v1/ai/threads": { "get": { "summary": "List persistent AI threads", "tags": ["AI & NLP"] }, "post": { "summary": "Create thread", "tags": ["AI & NLP"] } },
        "/api/v1/budgets": { "get": { "summary": "List monthly budgets", "tags": ["Planning"] }, "post": { "summary": "Set monthly category budget", "tags": ["Planning"] } },
        "/api/v1/budgets/{id}": { "delete": { "summary": "Delete budget", "tags": ["Planning"] } },
        "/api/v1/goals": { "get": { "summary": "List savings goals", "tags": ["Planning"] }, "post": { "summary": "Create savings goal", "tags": ["Planning"] } },
        "/api/v1/goals/{id}": { "delete": { "summary": "Delete savings goal", "tags": ["Planning"] } },
        "/api/v1/debts": { "get": { "summary": "List debts & receivables", "tags": ["Planning"] }, "post": { "summary": "Create debt/receivable", "tags": ["Planning"] } },
        "/api/v1/debts/{id}": { "delete": { "summary": "Delete debt/receivable", "tags": ["Planning"] } },
        "/api/v1/recurring": { "get": { "summary": "List recurring bills & installments", "tags": ["Planning"] }, "post": { "summary": "Create recurring bill", "tags": ["Planning"] } },
        "/api/v1/recurring/{id}": { "delete": { "summary": "Delete recurring bill", "tags": ["Planning"] } },
        "/api/v1/cheques": { "get": { "summary": "List Iranian Sayad cheques", "tags": ["Cheques"] }, "post": { "summary": "Register Sayad cheque", "tags": ["Cheques"] } },
        "/api/v1/cheques/{id}/clear": { "post": { "summary": "Clear cheque & atomically record bank transaction", "tags": ["Cheques"] } },
        "/api/v1/cheques/{id}": { "patch": { "summary": "Update cheque status (bounced/canceled)", "tags": ["Cheques"] }, "delete": { "summary": "Delete cheque", "tags": ["Cheques"] } },
        "/api/v1/import/batches": { "get": { "summary": "List Smart Import staging batches", "tags": ["Import Studio"] }, "post": { "summary": "Create staging batch", "tags": ["Import Studio"] } },
        "/api/v1/import/restore-json": { "post": { "summary": "Atomically restore full JSON backup snapshot", "tags": ["System"] } },
        "/api/v1/export/json": { "get": { "summary": "Export full JSON backup snapshot", "tags": ["System"] } },
        "/api/v1/export/csv": { "get": { "summary": "Export transactions CSV (UTF-8 BOM)", "tags": ["System"] } },
        "/api/v1/agent/tools": { "get": { "summary": "List edition-scoped local MCP tools & schemas", "tags": ["Local MCP & Agents"] } },
        "/api/v1/agent/execute": { "post": { "summary": "Execute an edition-scoped tool", "tags": ["Local MCP & Agents"] } },
        "/api/v1/agent/proposals": { "get": { "summary": "List Human-in-the-Loop approval queue", "tags": ["Local MCP & Agents"] } },
        "/api/v1/agent/keys": { "get": { "summary": "List scoped agent keys", "tags": ["Local MCP & Agents"] }, "post": { "summary": "Create scoped key", "tags": ["Local MCP & Agents"] } },
        "/api/v1/events": { "get": { "summary": "Real-time Server-Sent Events (SSE) stream", "tags": ["Realtime"] } },
        "/mcp": { "post": { "summary": "Strictly local Streamable HTTP MCP JSON-RPC 2.0 endpoint", "tags": ["Local MCP & Agents"] } }
    });

    if let Some(map) = paths.as_object_mut() {
        match edition {
            AppEdition::Personal => {
                map.insert("/api/v1/personal/summary".into(), json!({ "get": { "summary": "Safe-to-Spend Today, upcoming cheques & Jalali heatmap calendar", "tags": ["Personal"] } }));
                map.insert("/api/v1/personal/month-comparison".into(), json!({ "get": { "summary": "Month-over-month category spending delta", "tags": ["Personal"] } }));
                map.insert("/api/v1/personal/split-expense".into(), json!({ "post": { "summary": "Record shared Dong expense + friend receivables", "tags": ["Personal"] } }));
                map.insert("/api/v1/personal/budget-50-30-20".into(), json!({ "post": { "summary": "Auto-apply 50/30/20 personal monthly budgets", "tags": ["Personal"] } }));
            }
            AppEdition::Freelance => {
                map.insert("/api/v1/clients".into(), json!({ "get": { "summary": "List freelance clients", "tags": ["Freelance"] }, "post": { "summary": "Create client", "tags": ["Freelance"] } }));
                map.insert("/api/v1/projects".into(), json!({ "get": { "summary": "List freelance projects", "tags": ["Freelance"] }, "post": { "summary": "Create project", "tags": ["Freelance"] } }));
                map.insert("/api/v1/projects/{id}".into(), json!({ "patch": { "summary": "Update project", "tags": ["Freelance"] }, "delete": { "summary": "Delete project", "tags": ["Freelance"] } }));
                map.insert("/api/v1/milestones".into(), json!({ "get": { "summary": "List project milestones", "tags": ["Freelance"] }, "post": { "summary": "Create milestone", "tags": ["Freelance"] } }));
                map.insert("/api/v1/milestones/{id}/pay".into(), json!({ "post": { "summary": "Settle milestone & credit account", "tags": ["Freelance"] } }));
                map.insert("/api/v1/milestones/{id}/create-invoice".into(), json!({ "post": { "summary": "Generate formal invoice from milestone", "tags": ["Freelance"] } }));
                map.insert("/api/v1/invoices".into(), json!({ "get": { "summary": "List invoices", "tags": ["Freelance"] }, "post": { "summary": "Issue invoice", "tags": ["Freelance"] } }));
                map.insert("/api/v1/invoices/{id}/pay".into(), json!({ "post": { "summary": "Record invoice payment", "tags": ["Freelance"] } }));
                map.insert("/api/v1/invoices/{id}".into(), json!({ "delete": { "summary": "Delete unpaid invoice", "tags": ["Freelance"] } }));
                map.insert("/api/v1/analytics/freelance".into(), json!({ "get": { "summary": "Freelance collection & hourly analytics", "tags": ["Freelance"] } }));
                map.insert("/api/v1/analytics/project-profitability".into(), json!({ "get": { "summary": "Per-project P&L and tax reserve breakdown", "tags": ["Freelance"] } }));
            }
        }
    }

    json!({
        "openapi": "3.1.0",
        "info": {
            "title": format!("{} ({}) — Local-Only Accounting & MCP API", edition.app_name_en(), edition.app_name_fa()),
            "version": env!("CARGO_PKG_VERSION"),
            "description": format!("Strictly local (127.0.0.1) accounting API and native MCP server for {}. Zero cloud relay, SQLite WAL storage, Persian Jalali calendar, and Human-in-the-Loop agent safety.", edition.app_name_en())
        },
        "servers": [
            { "url": format!("http://127.0.0.1:{}", port), "description": format!("Local {} Server (Loopback Only)", edition.app_name_en()) }
        ],
        "components": {
            "securitySchemes": {
                "AgentBearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "Scoped local agent API key (nh_live_...)"
                }
            }
        },
        "security": [{ "AgentBearerAuth": [] }],
        "paths": paths
    })
}
