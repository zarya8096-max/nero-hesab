use serde_json::{json, Value};

pub fn openapi_spec(port: u16) -> Value {
    json!({
        "openapi": "3.1.0",
        "info": {
            "title": "Nero Hesab (نِرو حساب) Agent-First Accounting API",
            "version": env!("CARGO_PKG_VERSION"),
            "description": "Local-first, AI-Native Personal & Freelance Accounting API with Persian Jalali calendar, multi-currency accounts, freelance projects & invoices, Human-in-the-Loop agent proposal queue, SSE events, Webhooks, and native MCP endpoint (/mcp)."
        },
        "servers": [
            { "url": format!("http://127.0.0.1:{}", port), "description": "Local Nero Hesab Server" }
        ],
        "components": {
            "securitySchemes": {
                "AgentBearerAuth": {
                    "type": "http",
                    "scheme": "bearer",
                    "description": "Agent API key created in Nero Hesab Agent Hub (nh_live_...)"
                }
            }
        },
        "security": [{ "AgentBearerAuth": [] }],
        "paths": {
            "/api/v1/health": { "get": { "summary": "Server health & version", "tags": ["System"] } },
            "/api/v1/bootstrap": { "get": { "summary": "Single-shot ultra-fast bootstrap payload (overview, insights, accounts, categories, clients, projects, rates, proposals, settings)", "tags": ["System"] } },
            "/api/v1/overview": { "get": { "summary": "Full financial overview, Jalali trend, expense breakdown & runway", "tags": ["Analytics"] } },
            "/api/v1/insights": { "get": { "summary": "Financial Health Score (0-100), breakdown & prioritized Persian alerts", "tags": ["Analytics"] } },
            "/api/v1/forecast": { "post": { "summary": "Simulate 1-24 month Jalali cashflow & net worth projection", "tags": ["Analytics"] } },
            "/api/v1/analytics/freelance": { "get": { "summary": "Freelance collection rate, effective hourly rate & top clients", "tags": ["Freelance"] } },
            "/api/v1/accounts": {
                "get": { "summary": "List bank cards, cash, savings & crypto wallets", "tags": ["Accounts"] },
                "post": { "summary": "Create an account (policy-enforced)", "tags": ["Accounts"] }
            },
            "/api/v1/transactions": {
                "get": { "summary": "List/filter transactions (Jalali month, kind, account, search)", "tags": ["Transactions"] },
                "post": { "summary": "Record income or expense transaction (policy-enforced)", "tags": ["Transactions"] }
            },
            "/api/v1/transactions/batch": {
                "post": { "summary": "Batch import multiple transactions atomically (policy-enforced)", "tags": ["Transactions"] }
            },
            "/api/v1/transactions/{id}": {
                "get": { "summary": "Get single transaction by ID", "tags": ["Transactions"] },
                "patch": { "summary": "Update transaction & atomically adjust account balance", "tags": ["Transactions"] },
                "delete": { "summary": "Delete transaction & reverse balance impact", "tags": ["Transactions"] }
            },
            "/api/v1/transactions/transfer": {
                "post": { "summary": "Transfer funds between accounts (supports cross-currency)", "tags": ["Transactions"] }
            },
            "/api/v1/nlp/parse": {
                "post": { "summary": "Parse natural Persian text into structured transaction preview", "tags": ["AI & NLP"] }
            },
            "/api/v1/nlp/parse-sms": {
                "post": { "summary": "Parse one or multiple Iranian bank SMS notifications (auto Rial->Toman)", "tags": ["AI & NLP"] }
            },
            "/api/v1/ai/parse-receipt": {
                "post": { "summary": "Vision OCR receipt/POS slip extraction via Ollama Vision / OpenRouter / GPT-4o / Claude / Gemini", "tags": ["AI & NLP"] }
            },
            "/api/v1/ai/threads": {
                "get": { "summary": "List persistent AI Copilot conversation threads", "tags": ["AI & NLP"] },
                "post": { "summary": "Create AI Copilot conversation thread", "tags": ["AI & NLP"] }
            },
            "/api/v1/clients": {
                "get": { "summary": "List freelance clients & billing summary", "tags": ["Freelance"] },
                "post": { "summary": "Create freelance client", "tags": ["Freelance"] }
            },
            "/api/v1/projects": {
                "get": { "summary": "List freelance projects", "tags": ["Freelance"] },
                "post": { "summary": "Create freelance project", "tags": ["Freelance"] }
            },
            "/api/v1/invoices": {
                "get": { "summary": "List freelance invoices", "tags": ["Freelance"] },
                "post": { "summary": "Issue freelance invoice", "tags": ["Freelance"] }
            },
            "/api/v1/invoices/{id}/pay": {
                "post": { "summary": "Record payment for invoice & credit bank account", "tags": ["Freelance"] }
            },
            "/api/v1/budgets": {
                "get": { "summary": "List Jalali monthly budgets & spend alerts", "tags": ["Planning"] },
                "post": { "summary": "Set monthly category budget", "tags": ["Planning"] }
            },
            "/api/v1/goals": {
                "get": { "summary": "List savings goals", "tags": ["Planning"] },
                "post": { "summary": "Create savings goal", "tags": ["Planning"] }
            },
            "/api/v1/debts": {
                "get": { "summary": "List debts & receivables", "tags": ["Planning"] },
                "post": { "summary": "Create debt or receivable", "tags": ["Planning"] }
            },
            "/api/v1/recurring": {
                "get": { "summary": "List recurring subscriptions & bills", "tags": ["Planning"] },
                "post": { "summary": "Create recurring bill", "tags": ["Planning"] }
            },
            "/api/v1/agent/tools": { "get": { "summary": "List all canonical AI agent tools & JSON schemas", "tags": ["Agent Hub"] } },
            "/api/v1/agent/execute": { "post": { "summary": "Invoke any canonical accounting tool by name", "tags": ["Agent Hub"] } },
            "/api/v1/agent/proposals": { "get": { "summary": "List Human-in-the-Loop approval queue", "tags": ["Agent Hub"] } },
            "/api/v1/agent/proposals/{id}/approve": { "post": { "summary": "Approve & execute an agent proposal", "tags": ["Agent Hub"] } },
            "/api/v1/agent/proposals/{id}/reject": { "post": { "summary": "Reject an agent proposal", "tags": ["Agent Hub"] } },
            "/api/v1/agent/keys": {
                "get": { "summary": "List agent API keys", "tags": ["Agent Hub"] },
                "post": { "summary": "Create scoped agent API key", "tags": ["Agent Hub"] }
            },
            "/api/v1/ai/chat": { "post": { "summary": "Chat with built-in AI Copilot (Ollama / OpenRouter / OpenAI / Anthropic / Gemini / Offline)", "tags": ["AI & NLP"] } },
            "/api/v1/events": { "get": { "summary": "Server-Sent Events (SSE) real-time financial & agent event stream", "tags": ["Realtime"] } },
            "/mcp": { "post": { "summary": "Native Streamable HTTP Model Context Protocol (MCP) JSON-RPC 2.0 endpoint", "tags": ["MCP"] } }
        }
    })
}
