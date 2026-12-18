use crate::edition::AppEdition;
use crate::engine::LedgerEngine;
use crate::error::{CoreError, CoreResult};
use crate::models::*;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub is_write: bool,
    pub input_schema: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ResourceSpec {
    pub uri: String,
    pub name: String,
    pub description: String,
    pub mime_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PromptSpec {
    pub name: String,
    pub description: String,
}

pub fn list_tools() -> Vec<ToolSpec> {
    vec![
        ToolSpec {
            name: "get_financial_overview".into(),
            description: "Get complete financial dashboard snapshot: total net worth (IRT & USD), current Jalali date/month, monthly income/expense/savings rate, active freelance projects, outstanding invoices, debts, pending agent proposals, runway months, 6-month Jalali trend, and expense breakdown.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "list_accounts".into(),
            description: "List all bank cards, cash wallets, savings accounts, and crypto/FX wallets with live balances and IRT equivalents.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "include_archived": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "create_account".into(),
            description: "Create a new bank card, cash, savings, crypto, or FX account. Respects agent security policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string", "description": "Account display name in Persian or English" },
                    "account_type": { "type": "string", "enum": ["bank_card", "cash", "crypto", "fx", "savings"], "default": "bank_card" },
                    "currency": { "type": "string", "enum": ["IRT", "IRR", "USD", "USDT", "EUR", "AED"], "default": "IRT" },
                    "initial_balance": { "type": "number", "default": 0 },
                    "bank_name": { "type": "string" },
                    "card_number": { "type": "string" },
                    "sheba": { "type": "string" },
                    "color": { "type": "string", "default": "indigo" },
                    "reason": { "type": "string", "description": "Optional reason shown in human approval queue" }
                }
            }),
        },
        ToolSpec {
            name: "list_categories".into(),
            description: "List all income and expense categories with IDs, Persian names, icons, and colors.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["income", "expense"] }
                }
            }),
        },
        ToolSpec {
            name: "list_transactions".into(),
            description: "Query transactions with filters (kind, account_id, category_id, project_id, jalali_month like '1405/09', search text, limit).".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["income", "expense", "transfer"] },
                    "account_id": { "type": "string" },
                    "category_id": { "type": "string" },
                    "project_id": { "type": "string" },
                    "jalali_month": { "type": "string", "description": "Jalali year/month such as 1405/09" },
                    "search": { "type": "string" },
                    "limit": { "type": "integer", "default": 50 }
                }
            }),
        },
        ToolSpec {
            name: "record_transaction".into(),
            description: "Record an income or expense transaction and atomically update account balance. Supports Jalali ('1405/09/26') or ISO ('2026-12-17') date and idempotency_key. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["kind", "amount", "account_id", "title"],
                "properties": {
                    "kind": { "type": "string", "enum": ["income", "expense"] },
                    "amount": { "type": "number", "description": "Positive amount in account's currency (e.g. Toman for IRT accounts)" },
                    "account_id": { "type": "string", "description": "Target account ID from list_accounts" },
                    "category_id": { "type": "string", "description": "Optional category ID from list_categories" },
                    "project_id": { "type": "string", "description": "Optional freelance project ID" },
                    "client_id": { "type": "string", "description": "Optional freelance client ID" },
                    "title": { "type": "string", "description": "Short Persian description" },
                    "notes": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "occurred_at": { "type": "string", "description": "Date in Jalali YYYY/MM/DD or ISO YYYY-MM-DD (defaults to today)" },
                    "idempotency_key": { "type": "string" },
                    "reason": { "type": "string", "description": "Explanation shown to user if queued for approval" }
                }
            }),
        },
        ToolSpec {
            name: "transfer_funds".into(),
            description: "Transfer money between two accounts (supports cross-currency conversion like USDT to IRT). Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["from_account_id", "to_account_id", "amount"],
                "properties": {
                    "from_account_id": { "type": "string" },
                    "to_account_id": { "type": "string" },
                    "amount": { "type": "number" },
                    "to_amount": { "type": "number", "description": "Optional explicit destination amount for cross-currency transfer" },
                    "title": { "type": "string" },
                    "notes": { "type": "string" },
                    "occurred_at": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "parse_persian_transaction".into(),
            description: "Parse a natural-language Persian accounting sentence (e.g. '۲۵۰ هزار تومن قهوه از بلوبانک') into structured amount, kind, matched account, and category.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_clients".into(),
            description: "List all freelance clients with project counts, total billed, paid, and outstanding balances.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "create_client".into(),
            description: "Add a new freelance client. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": { "type": "string" },
                    "company": { "type": "string" },
                    "email": { "type": "string" },
                    "phone": { "type": "string" },
                    "telegram": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_projects".into(),
            description: "List freelance projects with contract amounts, received payments, remaining amounts, progress, and statuses.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["lead", "active", "review", "completed", "paused"] }
                }
            }),
        },
        ToolSpec {
            name: "create_project".into(),
            description: "Create a new freelance project for an existing client. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["client_id", "title", "contract_amount"],
                "properties": {
                    "client_id": { "type": "string" },
                    "title": { "type": "string" },
                    "description": { "type": "string" },
                    "pricing_type": { "type": "string", "enum": ["fixed", "hourly"], "default": "fixed" },
                    "contract_amount": { "type": "number" },
                    "currency": { "type": "string", "default": "IRT" },
                    "hourly_rate": { "type": "number" },
                    "status": { "type": "string", "enum": ["lead", "active", "review", "completed", "paused"], "default": "active" },
                    "due_date": { "type": "string" },
                    "tags": { "type": "array", "items": { "type": "string" } },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "update_project".into(),
            description: "Update a freelance project's progress (0-100), status, logged hours, or due date.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["project_id"],
                "properties": {
                    "project_id": { "type": "string" },
                    "status": { "type": "string", "enum": ["lead", "active", "review", "completed", "paused"] },
                    "progress": { "type": "integer", "minimum": 0, "maximum": 100 },
                    "logged_hours": { "type": "number" },
                    "due_date": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_invoices".into(),
            description: "List freelance invoices with line items, totals, paid amounts, remaining amounts, and statuses.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["draft", "sent", "partial", "paid", "overdue"] }
                }
            }),
        },
        ToolSpec {
            name: "create_invoice".into(),
            description: "Create a new multi-line freelance invoice for a client. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["client_id", "title", "items"],
                "properties": {
                    "client_id": { "type": "string" },
                    "project_id": { "type": "string" },
                    "title": { "type": "string" },
                    "currency": { "type": "string", "default": "IRT" },
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["description", "quantity", "unit_price"],
                            "properties": {
                                "description": { "type": "string" },
                                "quantity": { "type": "number" },
                                "unit_price": { "type": "number" }
                            }
                        }
                    },
                    "discount": { "type": "number", "default": 0 },
                    "tax_percent": { "type": "number", "default": 0 },
                    "due_date": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "mark_invoice_paid".into(),
            description: "Record a payment against an invoice and automatically create the linked income transaction in the target bank account. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["invoice_id", "account_id"],
                "properties": {
                    "invoice_id": { "type": "string" },
                    "account_id": { "type": "string" },
                    "amount": { "type": "number", "description": "Optional partial amount; defaults to full remaining invoice amount" },
                    "occurred_at": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_budgets".into(),
            description: "List monthly category budgets for a Jalali month (defaults to current month) with spent, remaining, percent used, and alert status.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "jalali_month": { "type": "string", "description": "Optional e.g. '1405/09'" }
                }
            }),
        },
        ToolSpec {
            name: "set_budget".into(),
            description: "Set or update a monthly spending budget limit for an expense category. Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["category_id", "limit_amount"],
                "properties": {
                    "category_id": { "type": "string" },
                    "limit_amount": { "type": "number" },
                    "jalali_month": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_debts".into(),
            description: "List all debts (payable) and receivables (receivable) with paid and remaining amounts.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "create_debt".into(),
            description: "Record a new receivable (طلب) or payable (بدهی). Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["kind", "person_name", "title", "total_amount"],
                "properties": {
                    "kind": { "type": "string", "enum": ["receivable", "payable"] },
                    "person_name": { "type": "string" },
                    "title": { "type": "string" },
                    "total_amount": { "type": "number" },
                    "currency": { "type": "string", "default": "IRT" },
                    "due_date": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_recurring_bills".into(),
            description: "List recurring subscriptions, rent, loans, and upcoming payment dates.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_savings_goals".into(),
            description: "List personal financial savings goals and progress percentages.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_proposals".into(),
            description: "List pending or historical AI agent proposals in the Human-in-the-Loop approval queue.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["pending", "approved", "rejected"] }
                }
            }),
        },
        ToolSpec {
            name: "get_exchange_rates".into(),
            description: "Get current currency exchange rates to Iranian Toman (IRT) for USD, USDT, EUR, AED.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "update_transaction".into(),
            description: "Edit an existing income or expense transaction (amount, account, category, title, notes, project, Jalali date) with atomic balance adjustment. Respects agent policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["transaction_id"],
                "properties": {
                    "transaction_id": { "type": "string" },
                    "amount": { "type": "number" },
                    "account_id": { "type": "string" },
                    "category_id": { "type": "string" },
                    "project_id": { "type": "string" },
                    "title": { "type": "string" },
                    "notes": { "type": "string" },
                    "occurred_at": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "parse_bank_sms_bulk".into(),
            description: "Parse one or multiple Iranian bank SMS notifications (Mellat, BluBank, Saman, Melli, Pasargad, Tejarat, etc.), automatically converting Rial to Toman and matching user accounts & categories.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string", "description": "One or more Iranian bank SMS texts separated by blank lines or ---" }
                }
            }),
        },
        ToolSpec {
            name: "import_transactions_batch".into(),
            description: "Record or propose a batch of transactions in one call (ideal after parse_bank_sms_bulk or OCR receipt parsing). Respects agent security policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["items"],
                "properties": {
                    "items": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["kind", "amount", "account_id", "title"],
                            "properties": {
                                "kind": { "type": "string", "enum": ["income", "expense"] },
                                "amount": { "type": "number" },
                                "account_id": { "type": "string" },
                                "category_id": { "type": "string" },
                                "title": { "type": "string" },
                                "notes": { "type": "string" },
                                "occurred_at": { "type": "string" },
                                "idempotency_key": { "type": "string" }
                            }
                        }
                    },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "get_financial_insights".into(),
            description: "Get the user's Financial Health Score (0-100), breakdown (savings, runway, budgets, freelance), 3-month averages, and prioritized smart Persian alerts.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "get_freelance_analytics".into(),
            description: "Get freelance performance metrics: collection rate, effective hourly rate, total contract value vs collected vs outstanding, and top clients.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "simulate_cashflow_forecast".into(),
            description: "Simulate future Jalali cashflow and projected net worth over 1-24 months with custom extra income or expense reduction scenarios.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "months": { "type": "integer", "default": 6, "minimum": 1, "maximum": 24 },
                    "extra_monthly_income_irt": { "type": "number", "default": 0 },
                    "expense_reduction_percent": { "type": "number", "default": 0 },
                    "include_open_invoices": { "type": "boolean", "default": true }
                }
            }),
        },
        ToolSpec {
            name: "list_import_batches".into(),
            description: "List all Smart Import Studio staging batches (from screenshots, Excel, CSV, SMS backups) with staged/committed/duplicate counts.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_import_items".into(),
            description: "List all staged draft transactions inside a Smart Import Studio batch.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["batch_id"],
                "properties": { "batch_id": { "type": "string" } }
            }),
        },
        ToolSpec {
            name: "commit_import_batch".into(),
            description: "Commit reviewed & selected staged transactions from a Smart Import batch into the real accounting ledger. Respects agent policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["batch_id"],
                "properties": {
                    "batch_id": { "type": "string" },
                    "item_ids": { "type": "array", "items": { "type": "string" } }
                }
            }),
        },
        ToolSpec {
            name: "get_personal_daily_summary".into(),
            description: "Get Nero Personal everyday summary: Safe-to-Spend Today allowance, Jalali monthly spending heatmap calendar (day 1..30), upcoming bills/installments, and personal savings goals.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_cheques".into(),
            description: "List Iranian Sayad cheques (payable or receivable) with due dates, days remaining, and status.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "status": { "type": "string", "enum": ["pending", "cleared", "bounced", "canceled"] }
                }
            }),
        },
        ToolSpec {
            name: "create_cheque".into(),
            description: "Register a new Iranian Sayad cheque (payable or receivable). Respects agent approval policy.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["party_name", "amount", "due_date"],
                "properties": {
                    "kind": { "type": "string", "enum": ["payable", "receivable"], "default": "payable" },
                    "sayad_id": { "type": "string", "description": "16-digit Sayad ID (optional)" },
                    "bank_name": { "type": "string" },
                    "party_name": { "type": "string" },
                    "amount": { "type": "number" },
                    "currency": { "type": "string", "default": "IRT" },
                    "due_date": { "type": "string", "description": "Jalali YYYY/MM/DD or ISO YYYY-MM-DD" },
                    "account_id": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "clear_cheque".into(),
            description: "Mark a pending cheque as cleared and atomically record the matching income/expense transaction on the bank account.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["cheque_id"],
                "properties": {
                    "cheque_id": { "type": "string" },
                    "account_id": { "type": "string" },
                    "occurred_at": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "get_month_comparison".into(),
            description: "Compare this Jalali month's spending against last month by category (amounts and percent changes).".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "record_split_expense".into(),
            description: "Record a shared/split expense (دُنگ): debits full paid amount from account and creates receivable debts for each friend's share.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["title", "total_amount", "my_share", "account_id", "participants"],
                "properties": {
                    "title": { "type": "string" },
                    "total_amount": { "type": "number" },
                    "my_share": { "type": "number" },
                    "account_id": { "type": "string" },
                    "category_id": { "type": "string" },
                    "participants": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["name", "share_amount"],
                            "properties": {
                                "name": { "type": "string" },
                                "share_amount": { "type": "number" }
                            }
                        }
                    }
                }
            }),
        },
        ToolSpec {
            name: "list_project_milestones".into(),
            description: "List freelance project milestones / payment phases (optionally filtered by project_id).".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "project_id": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "create_project_milestone".into(),
            description: "Add a new payment phase / milestone to a freelance project.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["project_id", "title", "amount"],
                "properties": {
                    "project_id": { "type": "string" },
                    "title": { "type": "string" },
                    "amount": { "type": "number" },
                    "currency": { "type": "string" },
                    "due_date": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "pay_project_milestone".into(),
            description: "Record payment received for a freelance project milestone, atomically crediting the account and updating project progress.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["milestone_id", "account_id"],
                "properties": {
                    "milestone_id": { "type": "string" },
                    "account_id": { "type": "string" },
                    "occurred_at": { "type": "string" },
                    "notes": { "type": "string" },
                    "reason": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "get_project_profitability".into(),
            description: "Get per-project P&L breakdown: contract value, received revenue, direct expenses, net profit margin, and effective hourly rate.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        // --- Pro Double-Entry Accounting Tools (All 3 Apps) ---
        ToolSpec {
            name: "get_trial_balance".into(),
            description: "Get the double-entry Trial Balance (تراز آزمایشی) proving total debits equal total credits across the Chart of Accounts.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "get_income_statement".into(),
            description: "Get official Income Statement / P&L (صورت سود و زیان) with revenue, COGS, gross profit, operating expenses, net profit, and VAT summary.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from_date": { "type": "string", "description": "Optional start date (Jalali YYYY/MM/DD or ISO YYYY-MM-DD)" },
                    "to_date": { "type": "string", "description": "Optional end date (Jalali YYYY/MM/DD or ISO YYYY-MM-DD)" }
                }
            }),
        },
        ToolSpec {
            name: "get_balance_sheet".into(),
            description: "Get official Balance Sheet (ترازنامه) showing Assets (cash, FX/gold, receivables, inventory), Liabilities (payables, cheques, VAT), and Net Equity.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_journal_entries".into(),
            description: "List double-entry General Journal documents (دفتر روزنامه و اسناد حسابداری) with debit and credit lines.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "limit": { "type": "integer", "default": 50 }
                }
            }),
        },
        ToolSpec {
            name: "get_ledger_integrity".into(),
            description: "Run automated accounting integrity audit (ممیزی سلامت دفتر): checks double-entry balance, equation sanity, stock non-negativity, reconciliation coverage, and fiscal lock.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "reconcile_account".into(),
            description: "Reconcile a bank account against actual bank statement balance and optionally post an adjustment transaction.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["account_id", "statement_balance"],
                "properties": {
                    "account_id": { "type": "string" },
                    "statement_balance": { "type": "number" },
                    "statement_date": { "type": "string" },
                    "post_adjustment": { "type": "boolean", "default": false },
                    "notes": { "type": "string" }
                }
            }),
        },
        // --- Nero Business ERP Tools (POS, Inventory, Parties, Commercial Invoices) ---
        ToolSpec {
            name: "get_business_summary".into(),
            description: "Get Nero Business executive dashboard: today sales & profit, monthly revenue/COGS/net profit, inventory valuation, low-stock items, customer receivables, supplier payables.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "list_products".into(),
            description: "Search store inventory products & services by name, SKU, barcode, or low-stock filter.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "query": { "type": "string" },
                    "low_stock_only": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "create_product".into(),
            description: "Create a new inventory product or service with SKU, barcode, buy/sell price, and opening stock.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name", "sell_price"],
                "properties": {
                    "name": { "type": "string" },
                    "sku": { "type": "string" },
                    "barcode": { "type": "string" },
                    "category": { "type": "string" },
                    "unit": { "type": "string" },
                    "buy_price": { "type": "number" },
                    "sell_price": { "type": "number" },
                    "stock_qty": { "type": "number" },
                    "min_stock_alert": { "type": "number" },
                    "is_service": { "type": "boolean" }
                }
            }),
        },
        ToolSpec {
            name: "adjust_stock".into(),
            description: "Adjust physical inventory quantity (+ for stock in, - for waste/stock out) and record a Stock Card movement.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["product_id", "qty_delta"],
                "properties": {
                    "product_id": { "type": "string" },
                    "qty_delta": { "type": "number" },
                    "unit_cost": { "type": "number" },
                    "notes": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_stock_movements".into(),
            description: "List inventory Stock Card (کاردکس انبار) movements for a product or all products.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "product_id": { "type": "string" },
                    "limit": { "type": "integer", "default": 60 }
                }
            }),
        },
        ToolSpec {
            name: "list_parties".into(),
            description: "List business customers and suppliers (اشخاص) with receivable/payable balances and credit limits.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["customer", "supplier"] }
                }
            }),
        },
        ToolSpec {
            name: "create_party".into(),
            description: "Create a new customer or supplier in Nero Business.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "kind": { "type": "string", "enum": ["customer", "supplier", "both"] },
                    "name": { "type": "string" },
                    "company": { "type": "string" },
                    "phone": { "type": "string" },
                    "credit_limit_irt": { "type": "number" }
                }
            }),
        },
        ToolSpec {
            name: "settle_party_balance".into(),
            description: "Record receiving payment from a customer or paying a supplier, updating account balance and double-entry journal.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["party_id", "direction", "amount_irt", "account_id"],
                "properties": {
                    "party_id": { "type": "string" },
                    "direction": { "type": "string", "enum": ["receive", "pay"] },
                    "amount_irt": { "type": "number" },
                    "account_id": { "type": "string" },
                    "notes": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_business_invoices".into(),
            description: "List commercial sales (POS), purchase, and return invoices with VAT, COGS, and gross profit.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "kind": { "type": "string", "enum": ["sale", "purchase", "sale_return", "purchase_return"] },
                    "limit": { "type": "integer", "default": 50 }
                }
            }),
        },
        ToolSpec {
            name: "create_business_invoice".into(),
            description: "Create a POS sales invoice, supplier purchase bill, or return — atomically updates stock, WAC cost, VAT, account balance, party ledger, and double-entry journal!".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["items"],
                "properties": {
                    "kind": { "type": "string", "enum": ["sale", "purchase", "sale_return"], "default": "sale" },
                    "party_id": { "type": "string" },
                    "party_name": { "type": "string" },
                    "items": { "type": "array", "items": { "type": "object" } },
                    "discount": { "type": "number" },
                    "vat_percent": { "type": "number" },
                    "paid_amount": { "type": "number" },
                    "payment_method": { "type": "string" },
                    "account_id": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "get_cash_flow_statement".into(),
            description: "Generate official 3-section Cash Flow Statement (Operating, Investing, Financing cash inflows/outflows and ending cash).".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from_date": { "type": "string" },
                    "to_date": { "type": "string" }
                }
            }),
        },
        // =====================================================================
        // v3.0.0 NERO CORPORATE ERP TOOLS (COST CENTERS, PAYROLL, ASSETS, PETTY CASH, TAX & CLOSING)
        // =====================================================================
        ToolSpec {
            name: "get_corporate_summary".into(),
            description: "Get executive Corporate CFO dashboard summary: cash & banks, petty cash, fixed assets book value, active employees, monthly payroll cost, P&L, pending petty vouchers, VAT, shareholders capital, and cost-center report.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "list_cost_centers".into(),
            description: "List all corporate cost centers / departments with monthly budgets and managers.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "create_cost_center".into(),
            description: "Create a new corporate cost center / department with code, manager, and monthly budget.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "code": { "type": "string" },
                    "name": { "type": "string" },
                    "manager_name": { "type": "string" },
                    "monthly_budget_irt": { "type": "number" },
                    "color": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "get_cost_center_report".into(),
            description: "Generate departmental P&L and budget variance report by cost center for a Jalali month.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "jalali_month": { "type": "string", "description": "Optional Jalali month e.g. 1405/09" }
                }
            }),
        },
        ToolSpec {
            name: "list_employees".into(),
            description: "List corporate employees with salaries, allowances, social security rates (7%/23%), Iranian salary tax preview, and net pay.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "include_inactive": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "create_employee".into(),
            description: "Register a new corporate employee with Iranian salary, housing/food allowances, social security rates, and cost center.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["full_name", "role_title", "base_salary_irt"],
                "properties": {
                    "full_name": { "type": "string" },
                    "role_title": { "type": "string" },
                    "department": { "type": "string" },
                    "cost_center_id": { "type": "string" },
                    "base_salary_irt": { "type": "number" },
                    "housing_allowance_irt": { "type": "number" },
                    "food_allowance_irt": { "type": "number" },
                    "children_count": { "type": "integer" },
                    "other_allowance_irt": { "type": "number" }
                }
            }),
        },
        ToolSpec {
            name: "list_payroll_runs".into(),
            description: "List monthly corporate payroll runs with per-employee payslips, social security, tax, and journal references.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "run_monthly_payroll".into(),
            description: "Generate monthly Iranian payroll for all active employees with 7%/23% social security, progressive salary tax, and automatic balanced double-entry journal entry.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "jalali_month": { "type": "string" },
                    "pay_immediately": { "type": "boolean", "default": false },
                    "account_id": { "type": "string" },
                    "notes": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_fixed_assets".into(),
            description: "List corporate fixed assets with purchase cost, salvage value, accumulated depreciation, monthly depreciation, and net book value.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "create_fixed_asset".into(),
            description: "Register a new fixed asset and post balanced double-entry journal entry (GL 1510 vs Bank 1010 or Equity 3100).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["name", "purchase_cost_irt"],
                "properties": {
                    "name": { "type": "string" },
                    "category": { "type": "string" },
                    "cost_center_id": { "type": "string" },
                    "purchase_cost_irt": { "type": "number" },
                    "salvage_value_irt": { "type": "number" },
                    "useful_life_months": { "type": "integer", "default": 60 },
                    "depreciation_method": { "type": "string", "enum": ["straight_line", "declining_balance"] },
                    "account_id": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "run_monthly_depreciation".into(),
            description: "Run monthly depreciation for all eligible active fixed assets and post consolidated balanced double-entry journal (Dr 6400 / Cr 1590).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "jalali_month": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "list_petty_cash_funds".into(),
            description: "List corporate petty cash (imprest) funds, custodians, limits, balances, and pending voucher counts.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "create_petty_cash_voucher".into(),
            description: "Submit a petty cash expense voucher (pending approval or auto-approved with automatic Dr Expense / Cr 1020 journal).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["fund_id", "title", "amount_irt"],
                "properties": {
                    "fund_id": { "type": "string" },
                    "title": { "type": "string" },
                    "amount_irt": { "type": "number" },
                    "gl_code": { "type": "string", "default": "6100" },
                    "cost_center_id": { "type": "string" },
                    "auto_approve": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "review_petty_cash_voucher".into(),
            description: "Approve or reject a pending petty cash voucher; approval deducts imprest balance and posts balanced double-entry expense journal.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["voucher_id", "approve"],
                "properties": {
                    "voucher_id": { "type": "string" },
                    "approve": { "type": "boolean" }
                }
            }),
        },
        ToolSpec {
            name: "list_shareholders".into(),
            description: "List corporate shareholders, ownership percentages, national IDs, and contributed capital.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {}, "additionalProperties": false }),
        },
        ToolSpec {
            name: "get_quarterly_tax_report".into(),
            description: "Generate Iranian Quarterly Tax / Article 169 VAT & Payroll Tax report grouped by B2B customer and supplier.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from_date": { "type": "string" },
                    "to_date": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "close_fiscal_year".into(),
            description: "Close temporary revenue/expense accounts to Retained Earnings (GL 3200), optionally allocate 5% Commercial Code Art. 140 Legal Reserve (GL 3150), and lock the period.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["fiscal_year_label"],
                "properties": {
                    "fiscal_year_label": { "type": "string" },
                    "closing_date": { "type": "string" },
                    "lock_period": { "type": "boolean", "default": true },
                    "allocate_legal_reserve": { "type": "boolean", "default": true }
                }
            }),
        },
        // v3.1.0 Iranian National Accounting Standards (1-43 — Business & Corporate ONLY; never Personal/Freelance!)
        ToolSpec {
            name: "get_iranian_standards_compliance".into(),
            description: "Run live compliance audit against official Iranian National Accounting Standards (Audit Organization of Iran — Standards 1 to 43, including Standard 43 effective 1404) scoped to this edition, returning actionable period-end metrics.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "post_inventory_lcnrv_adjustment".into(),
            description: "Iranian Accounting Standard 8 (Inventory LCNRV): evaluate all physical SKUs for Lower of Cost or Net Realizable Value and post balanced adjustment journal (Dr 6450 / Cr 1390).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "as_of_date": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "run_fx_revaluation".into(),
            description: "Iranian Accounting Standard 16 (FX Revaluation): revalue foreign-currency/gold accounts to current exchange rates and post balanced FX gain (4310) / loss (6420) journal.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "entry_date": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "post_severance_accrual".into(),
            description: "Iranian Accounting Standard 33 & Labor Law Art. 24: compute accrued employee end-of-service severance benefits and post balanced accrual journal (Dr 6320 / Cr 2310).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "as_of_date": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "post_corporate_tax_provision".into(),
            description: "Iranian Accounting Standard 35 & Tax Law Art. 105: compute 25% corporate income tax provision on EBT and post balanced journal (Dr 6500 / Cr 2210).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from_date": { "type": "string" },
                    "as_of_date": { "type": "string" },
                    "tax_rate_percent": { "type": "number", "default": 25.0 }
                }
            }),
        },
        ToolSpec {
            name: "list_revenue_contracts".into(),
            description: "Iranian Accounting Standard 43 (IFRS 15): list customer revenue contracts, performance obligations, advances (GL 2160), and recognized revenue.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "create_revenue_contract".into(),
            description: "Iranian Accounting Standard 43 (IFRS 15): create a customer contract with distinct performance obligations and record any advance payment as Contract Liability (GL 2160).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["customer_name", "title", "obligations"],
                "properties": {
                    "contract_number": { "type": "string" },
                    "party_id": { "type": "string" },
                    "customer_name": { "type": "string" },
                    "title": { "type": "string" },
                    "initial_advance_irt": { "type": "number", "default": 0 },
                    "account_id": { "type": "string" },
                    "obligations": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["title", "allocated_price_irt"],
                            "properties": {
                                "title": { "type": "string" },
                                "allocated_price_irt": { "type": "number" },
                                "satisfaction_method": { "type": "string", "enum": ["point_in_time", "over_time"], "default": "point_in_time" }
                            }
                        }
                    }
                }
            }),
        },
        ToolSpec {
            name: "satisfy_contract_obligation".into(),
            description: "Iranian Accounting Standard 43 Step 5: mark a performance obligation satisfied (or partial %) and automatically recognize revenue (Dr 2160/1200 -> Cr 4100).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["obligation_id"],
                "properties": {
                    "obligation_id": { "type": "string" },
                    "progress_percent": { "type": "number", "default": 100.0 },
                    "satisfied_date": { "type": "string" },
                    "cost_center_id": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "recognize_lease_rou_asset".into(),
            description: "Iranian Accounting Standard 44 (IFRS 16 — Leases, effective 1405): calculate Present Value (PV) of lease payments and recognize Right-of-Use Asset (GL 1550) & Lease Liability (GL 2320).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["title", "monthly_rent_irt", "term_months"],
                "properties": {
                    "title": { "type": "string" },
                    "monthly_rent_irt": { "type": "number" },
                    "term_months": { "type": "integer" },
                    "annual_discount_rate_pct": { "type": "number", "default": 24.0 },
                    "start_date": { "type": "string" },
                    "cost_center_id": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "auto_reconcile_bank_statement".into(),
            description: "Auto-reconcile bank statement CSV or rows against unreconciled ledger transactions (supports exact match, fee tolerance, and 1-to-N Shaparak split settlements).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["account_id"],
                "properties": {
                    "account_id": { "type": "string" },
                    "statement_ending_balance_irt": { "type": "number" },
                    "fee_tolerance_irt": { "type": "number", "default": 5000 },
                    "date_window_days": { "type": "integer", "default": 3 },
                    "auto_mark_matched": { "type": "boolean", "default": false },
                    "csv_text": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "calculate_check_rasgiri".into(),
            description: "Calculate exact Iranian Sayad Cheque Ras-Giri (رأس‌گیری چک‌های صیادی): Jalali dollar-weighted average maturity date and optional discounted Present Value.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "cheque_ids": { "type": "array", "items": { "type": "string" } },
                    "base_date": { "type": "string" },
                    "monthly_discount_rate_pct": { "type": "number", "default": 0 }
                }
            }),
        },
        ToolSpec {
            name: "estimate_freelance_art131_tax".into(),
            description: "Estimate annual Iranian progressive income tax for freelancers under Direct Taxes Act Art. 131 & Art. 101 exemption.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "jalali_year": { "type": "integer" },
                    "custom_exemption_irt": { "type": "number" }
                }
            }),
        },
        ToolSpec {
            name: "compute_vat_pro_rata_return".into(),
            description: "Compute Quarterly VAT Pro-Rata Return (Art. 8 of 1400 VAT Act) with optional closing journal entry.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "from_date": { "type": "string" },
                    "to_date": { "type": "string" },
                    "exempt_sales_irt": { "type": "number", "default": 0 },
                    "prior_credit_irt": { "type": "number", "default": 0 },
                    "post_closing_voucher": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "calculate_std44_lease_schedule".into(),
            description: "Generate full month-by-month Iranian Standard 44 (IFRS 16) Lease Liability & ROU Asset amortization schedule.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["asset_title", "monthly_payment_irt", "term_months"],
                "properties": {
                    "asset_title": { "type": "string" },
                    "monthly_payment_irt": { "type": "number" },
                    "term_months": { "type": "integer" },
                    "annual_discount_rate_pct": { "type": "number", "default": 24.0 }
                }
            }),
        },
        ToolSpec {
            name: "test_asset_impairment_std32".into(),
            description: "Run Iranian Standard 32 fixed asset impairment test and optionally post impairment loss journal (Dr 6450 / Cr 1590).".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "required": ["asset_id", "fair_value_less_disposal_irt", "value_in_use_irt"],
                "properties": {
                    "asset_id": { "type": "string" },
                    "fair_value_less_disposal_irt": { "type": "number" },
                    "value_in_use_irt": { "type": "number" },
                    "post_voucher": { "type": "boolean", "default": false }
                }
            }),
        },
        ToolSpec {
            name: "get_personal_portfolio".into(),
            description: "Get personal wealth allocation across liquid bank cards, FX/gold/crypto inflation hedges, and savings accounts plus due recurring bills.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "run_forensic_audit".into(),
            description: "Run deterministic Forensic Audit: Benford's Law first-digit test (MAD/Chi-square), duplicate payment detection, category Z-score outliers, split-below-threshold fraud checks, and institutional financial ratios.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "validate_iranian_identifier".into(),
            description: "Deterministically validate Iranian National Code (Mod-11), Corporate Legal ID (Mod-11), 16-digit Shetab Card (Luhn + 32-bank BIN lookup), 26-char Sheba IBAN (ISO 7064 Mod-97 + CBI bank lookup), or 16-digit Sayad ID.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["value"],
                "properties": {
                    "kind": { "type": "string", "enum": ["auto", "national_code", "legal_id", "card", "sheba", "sayad"], "default": "auto" },
                    "value": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "eval_financial_expression".into(),
            description: "Evaluate deterministic exact financial math expressions with Persian/Latin digits, k/m/b/هزار/میلیون/میلیارد suffixes, Rial conversion, and percentages (e.g. '=450000*3 + 10%').".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["expr"],
                "properties": {
                    "expr": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "manage_auto_rules".into(),
            description: "List, create/update, or delete persistent offline deterministic auto-categorization rules (without needing AI) applied to Persian NLP, SMS bulk parsing, and file imports.".into(),
            is_write: true,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "action": { "type": "string", "enum": ["list", "upsert", "delete"], "default": "list" },
                    "rule_id": { "type": "string", "description": "Required when action='delete'" },
                    "pattern": { "type": "string", "description": "Required when action='upsert'" },
                    "match_kind": { "type": "string", "enum": ["contains", "starts_with", "exact"], "default": "contains" },
                    "target_kind": { "type": "string", "enum": ["income", "expense", "transfer"] },
                    "category_id": { "type": "string" },
                    "account_id": { "type": "string" },
                    "clean_title": { "type": "string" }
                }
            }),
        },
        ToolSpec {
            name: "detect_recurring_patterns".into(),
            description: "Automatically discover hidden periodic subscriptions, rent, bills, and salaries from transaction history using inter-arrival CV periodicity analysis.".into(),
            is_write: false,
            input_schema: json!({ "type": "object", "properties": {} }),
        },
        ToolSpec {
            name: "classify_transaction_smart".into(),
            description: "Run deterministic 4-tier classifier (AutoRule -> Fuzzy Merchant Damerau-Levenshtein -> Live SQLite Multinomial Naive Bayes -> Keyword Fallback) with top-3 probabilities.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["text"],
                "properties": {
                    "text": { "type": "string" },
                    "kind": { "type": "string", "enum": ["expense", "income"], "default": "expense" },
                    "amount_irt": { "type": "number" }
                }
            }),
        },
        ToolSpec {
            name: "calculate_xirr".into(),
            description: "Compute exact annualized Internal Rate of Return (XIRR) for irregular Jalali or ISO cashflows using safeguarded Newton-Raphson with bisection fallback.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["events"],
                "properties": {
                    "events": {
                        "type": "array",
                        "items": {
                            "type": "object",
                            "required": ["date", "amount_irt"],
                            "properties": {
                                "date": { "type": "string" },
                                "amount_irt": { "type": "number" }
                            }
                        }
                    }
                }
            }),
        },
        ToolSpec {
            name: "optimize_debt_payoff".into(),
            description: "Compare Avalanche vs Snowball debt payoff strategies month-by-month with exact interest savings and payoff order.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "required": ["monthly_budget_irt"],
                "properties": {
                    "monthly_budget_irt": { "type": "number" },
                    "default_annual_rate_pct": { "type": "number", "default": 23.0 },
                    "debts": { "type": "array" }
                }
            }),
        },
        ToolSpec {
            name: "get_inventory_optimization".into(),
            description: "Run ABC revenue classification, 60-day velocity, 95% service-level Safety Stock + Dynamic Reorder Point (ROP), Economic Order Quantity (EOQ), and dead-stock capital analysis.".into(),
            is_write: false,
            input_schema: json!({
                "type": "object",
                "properties": {
                    "lead_time_days": { "type": "number", "default": 7.0 },
                    "ordering_cost_irt": { "type": "number", "default": 500000.0 },
                    "holding_cost_pct": { "type": "number", "default": 24.0 }
                }
            }),
        },
    ]
}

const FREELANCE_ONLY_TOOLS: &[&str] = &[
    "list_clients",
    "create_client",
    "list_projects",
    "create_project",
    "update_project",
    "list_invoices",
    "create_invoice",
    "mark_invoice_paid",
    "get_freelance_analytics",
    "list_project_milestones",
    "create_project_milestone",
    "pay_project_milestone",
    "get_project_profitability",
    "estimate_freelance_art131_tax",
];

const PERSONAL_ONLY_TOOLS: &[&str] = &[
    "get_personal_daily_summary",
    "record_split_expense",
    "get_personal_portfolio",
];

const BUSINESS_ONLY_TOOLS: &[&str] = &[
    "get_business_summary",
    "list_products",
    "create_product",
    "adjust_stock",
    "list_stock_movements",
    "post_inventory_lcnrv_adjustment",
    "get_inventory_optimization",
];

const COMMERCIAL_SHARED_TOOLS: &[&str] = &[
    "list_parties",
    "create_party",
    "settle_party_balance",
    "list_business_invoices",
    "create_business_invoice",
    "get_iranian_standards_compliance",
    "compute_vat_pro_rata_return",
];

const CORPORATE_ONLY_TOOLS: &[&str] = &[
    "get_corporate_summary",
    "list_cost_centers",
    "create_cost_center",
    "get_cost_center_report",
    "list_employees",
    "create_employee",
    "list_payroll_runs",
    "run_monthly_payroll",
    "list_fixed_assets",
    "create_fixed_asset",
    "run_monthly_depreciation",
    "list_petty_cash_funds",
    "create_petty_cash_voucher",
    "review_petty_cash_voucher",
    "list_shareholders",
    "get_quarterly_tax_report",
    "close_fiscal_year",
    "run_fx_revaluation",
    "post_severance_accrual",
    "post_corporate_tax_provision",
    "list_revenue_contracts",
    "create_revenue_contract",
    "satisfy_contract_obligation",
    "recognize_lease_rou_asset",
    "calculate_std44_lease_schedule",
    "test_asset_impairment_std32",
];

pub fn is_tool_allowed_for_edition(tool_name: &str, edition: AppEdition) -> bool {
    match edition {
        AppEdition::Personal => {
            !FREELANCE_ONLY_TOOLS.contains(&tool_name)
                && !BUSINESS_ONLY_TOOLS.contains(&tool_name)
                && !COMMERCIAL_SHARED_TOOLS.contains(&tool_name)
                && !CORPORATE_ONLY_TOOLS.contains(&tool_name)
        }
        AppEdition::Freelance => {
            !PERSONAL_ONLY_TOOLS.contains(&tool_name)
                && !BUSINESS_ONLY_TOOLS.contains(&tool_name)
                && !COMMERCIAL_SHARED_TOOLS.contains(&tool_name)
                && !CORPORATE_ONLY_TOOLS.contains(&tool_name)
        }
        AppEdition::Business => {
            !PERSONAL_ONLY_TOOLS.contains(&tool_name)
                && !FREELANCE_ONLY_TOOLS.contains(&tool_name)
                && !CORPORATE_ONLY_TOOLS.contains(&tool_name)
        }
        AppEdition::Corporate => {
            !PERSONAL_ONLY_TOOLS.contains(&tool_name)
                && !FREELANCE_ONLY_TOOLS.contains(&tool_name)
                && !BUSINESS_ONLY_TOOLS.contains(&tool_name)
        }
    }
}

pub fn list_tools_for_edition(edition: AppEdition) -> Vec<ToolSpec> {
    list_tools()
        .into_iter()
        .filter(|t| is_tool_allowed_for_edition(&t.name, edition))
        .collect()
}

pub fn list_resources() -> Vec<ResourceSpec> {
    list_resources_for_edition(AppEdition::Freelance)
}

pub fn list_resources_for_edition(edition: AppEdition) -> Vec<ResourceSpec> {
    let mut res = vec![
        ResourceSpec {
            uri: "nero://overview".into(),
            name: "نمای کلی مالی (Financial Overview)".into(),
            description: "Current net worth, monthly cashflow, savings rate, runway, and expense breakdown".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://accounts".into(),
            name: "حساب‌ها و کارت‌های بانکی (Accounts)".into(),
            description: "All active bank cards, cash, savings, gold, and FX wallets".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://recent-transactions".into(),
            name: "آخرین تراکنش‌ها (Recent Transactions)".into(),
            description: "Latest 30 income, expense, and transfer transactions".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://budgets/current".into(),
            name: "بودجه ماه جاری (Current Month Budgets)".into(),
            description: "Current Jalali month spending vs category budgets".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://cheques".into(),
            name: "چک‌های صیادی (Sayad Cheques)".into(),
            description: "Pending and cleared payable/receivable Sayad cheques".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://rates".into(),
            name: "نرخ ارز و طلا (Rates)".into(),
            description: "Currency, gold (18k), and coin valuation rates to Toman (IRT)".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://accounting/trial-balance".into(),
            name: "تراز آزمایشی دوطرفه (Trial Balance)".into(),
            description: "Double-entry General Ledger Trial Balance verifying debits == credits".into(),
            mime_type: "application/json".into(),
        },
        ResourceSpec {
            uri: "nero://accounting/balance-sheet".into(),
            name: "ترازنامه رسمی (Balance Sheet)".into(),
            description: "Official Assets, Liabilities & Net Equity statement".into(),
            mime_type: "application/json".into(),
        },
    ];
    match edition {
        AppEdition::Personal => {
            res.push(ResourceSpec {
                uri: "nero://personal/daily-summary".into(),
                name: "خلاصه روزانه شخصی (Safe-to-Spend & Calendar)".into(),
                description: "Safe-to-Spend Today allowance, Jalali monthly spending heatmap, bills & goals".into(),
                mime_type: "application/json".into(),
            });
        }
        AppEdition::Freelance => {
            res.push(ResourceSpec {
                uri: "nero://freelance/projects".into(),
                name: "پروژه‌های فریلنسری (Freelance Projects)".into(),
                description: "All freelance projects with progress, milestones, received payments, and remaining receivables".into(),
                mime_type: "application/json".into(),
            });
        }
        AppEdition::Business => {
            res.push(ResourceSpec {
                uri: "nero://business/summary".into(),
                name: "خلاصه فروشگاه و سود و زیان (Business Summary)".into(),
                description: "Today & monthly sales, COGS, gross/net profit, VAT, low-stock items, receivables & payables".into(),
                mime_type: "application/json".into(),
            });
            res.push(ResourceSpec {
                uri: "nero://business/inventory".into(),
                name: "موجودی انبار و کالاها (Inventory Catalog)".into(),
                description: "All active store products with SKU, barcode, weighted average cost, sell price & stock qty".into(),
                mime_type: "application/json".into(),
            });
            res.push(ResourceSpec {
                uri: "nero://accounting/iranian-standards".into(),
                name: "انطباق استانداردهای بازرگانی ایران (Iranian Commercial Standards)".into(),
                description: "Live compliance report against key Iranian commercial accounting standards (1, 2, 8, 16, 34, 43)".into(),
                mime_type: "application/json".into(),
            });
        }
        AppEdition::Corporate => {
            res.push(ResourceSpec {
                uri: "nero://corporate/summary".into(),
                name: "داشبورد مدیر مالی شرکتی (Corporate CFO Summary)".into(),
                description: "Cash, petty cash, fixed assets book value, payroll, cost centers, VAT, and fiscal closings".into(),
                mime_type: "application/json".into(),
            });
            res.push(ResourceSpec {
                uri: "nero://corporate/cost-centers".into(),
                name: "گزارش مراکز هزینه و بودجه (Cost Center P&L)".into(),
                description: "Departmental revenues, expenses, payroll costs, and budget variance".into(),
                mime_type: "application/json".into(),
            });
            res.push(ResourceSpec {
                uri: "nero://corporate/payroll".into(),
                name: "لیست پرسنل و حقوق (Employees & Payroll)".into(),
                description: "Active employees, social security (7%/23%), salary tax, and recent payroll runs".into(),
                mime_type: "application/json".into(),
            });
            res.push(ResourceSpec {
                uri: "nero://accounting/iranian-standards".into(),
                name: "انطباق ۴۳ استاندارد حسابداری ایران (Iranian Accounting Standards 1-43)".into(),
                description: "Full 43 official Iranian National Accounting Standards compliance report (Audit Organization of Iran)".into(),
                mime_type: "application/json".into(),
            });
        }
    }
    res
}

pub fn read_resource(engine: &LedgerEngine, uri: &str) -> CoreResult<Value> {
    match uri {
        "nero://overview" => Ok(json!(engine.get_overview()?)),
        "nero://accounts" => Ok(json!(engine.list_accounts(false)?)),
        "nero://recent-transactions" => Ok(json!(engine.list_transactions(TransactionFilter {
            limit: Some(30),
            ..Default::default()
        })?)),
        "nero://freelance/projects" if engine.edition() == AppEdition::Freelance => Ok(json!(engine.list_projects(None)?)),
        "nero://personal/daily-summary" if engine.edition() == AppEdition::Personal => Ok(json!(engine.get_personal_summary()?)),
        "nero://business/summary" if engine.edition() == AppEdition::Business => Ok(json!(engine.get_business_summary()?)),
        "nero://business/inventory" if engine.edition() == AppEdition::Business => Ok(json!(engine.list_products(None, false)?)),
        "nero://corporate/summary" if engine.edition() == AppEdition::Corporate => Ok(json!(engine.get_corporate_summary()?)),
        "nero://corporate/cost-centers" if engine.edition() == AppEdition::Corporate => Ok(json!(engine.get_cost_center_report(None)?)),
        "nero://corporate/payroll" if engine.edition() == AppEdition::Corporate => Ok(json!({
            "employees": engine.list_employees(false)?,
            "recent_runs": engine.list_payroll_runs()?
        })),
        "nero://accounting/trial-balance" => Ok(json!(engine.get_trial_balance()?)),
        "nero://accounting/balance-sheet" => Ok(json!(engine.get_balance_sheet()?)),
        "nero://accounting/iranian-standards"
            if matches!(engine.edition(), AppEdition::Business | AppEdition::Corporate) =>
        {
            Ok(json!(engine.get_iranian_standards_compliance()?))
        }
        "nero://cheques" => Ok(json!(engine.list_cheques(None)?)),
        "nero://budgets/current" => Ok(json!(engine.list_budgets(None)?)),
        "nero://rates" => Ok(json!(engine.list_exchange_rates()?)),
        other => Err(CoreError::NotFound(format!("Resource '{}' not found", other))),
    }
}

pub fn list_prompts() -> Vec<PromptSpec> {
    list_prompts_for_edition(AppEdition::Freelance)
}

pub fn list_prompts_for_edition(edition: AppEdition) -> Vec<PromptSpec> {
    let mut list = vec![
        PromptSpec {
            name: "monthly_financial_review".into(),
            description: "تحلیل جامع وضعیت مالی ماه جاری، نرخ پس‌انداز، انحراف بودجه و پیشنهادهای عملی به فارسی".into(),
        },
        PromptSpec {
            name: "cashflow_runway_check".into(),
            description: "محاسبه ذخیره مالی (Runway)، نرخ هزینه و بررسی اقساط، چک‌ها و تعهدات پیش‌رو".into(),
        },
    ];
    match edition {
        AppEdition::Personal => {
            list.push(PromptSpec {
                name: "personal_daily_checkin".into(),
                description: "بررسی خرج مجاز امروز، چک‌ها و اقساط نزدیک و مقایسه خرج این ماه با ماه قبل".into(),
            });
        }
        AppEdition::Freelance => {
            list.push(PromptSpec {
                name: "freelance_receivables_followup".into(),
                description: "بررسی فاکتورهای باز، مایلستون‌ها، طلب از کارفرمایان و نگارش پیام پیگیری محترمانه فارسی".into(),
            });
        }
        AppEdition::Business => {
            list.push(PromptSpec {
                name: "business_daily_report".into(),
                description: "گزارش جامع فروش روزانه/ماهانه، حاشیه سود، کالاهای کم‌موجودی انبار، نسیه مشتریان و وضعیت تراز آزمایشی".into(),
            });
        }
        AppEdition::Corporate => {
            list.push(PromptSpec {
                name: "corporate_cfo_briefing".into(),
                description: "گزارش هیئت‌مدیره: سود و زیان، جریان نقدی، حقوق و دستمزد، انحراف بودجه مراکز هزینه، تنخواه‌های باز و گزارش فصلی مالیات".into(),
            });
        }
    }
    list
}

pub fn get_prompt_messages(name: &str) -> CoreResult<Value> {
    let prompt_text = match name {
        "monthly_financial_review" => "با استفاده از ابزارهای get_financial_overview، get_income_statement و get_ledger_integrity یک گزارش تحلیلی شفاف، خلاصه و کاربردی به زبان فارسی از وضعیت مالی این ماه من تهیه کن.",
        "personal_daily_checkin" => "با استفاده از get_personal_daily_summary، list_cheques و get_month_comparison بگو امروز چقدر می‌توانم با خیال راحت خرج کنم، کدام چک‌ها یا قبوض نزدیک هستند و خرج این ماهم نسبت به ماه قبل چه تغییری داشته است.",
        "freelance_receivables_followup" => "با استفاده از ابزارهای list_projects، list_project_milestones، list_invoices و list_clients فهرست فاکتورها و مایلستون‌های پرداخت‌نشده و پروژه‌های فعال را بررسی کن و برای هر کارفرمای دارای مانده پرداخت، یک پیام پیگیری محترمانه و حرفه‌ای فارسی آماده کن.",
        "business_daily_report" => "با استفاده از ابزارهای get_business_summary، get_income_statement، list_products (با low_stock_only=true) و get_trial_balance گزارش مدیریتی دقیق فروش، سود ناخالص و خالص، کالاهای نیازمند سفارش مجدد، مطالبات مشتریان و وضعیت تراز حسابداری فروشگاه را به فارسی آماده کن.",
        "corporate_cfo_briefing" => "با استفاده از get_corporate_summary، get_cost_center_report، get_income_statement، get_cash_flow_statement، get_quarterly_tax_report و get_trial_balance یک گزارش جامع مدیر مالی (CFO Briefing) برای هیئت‌مدیره شامل سودآوری، وضعیت مراکز هزینه، حقوق و بیمه، تنخواه‌های منتظر تایید، مالیات ارزش افزوده و سلامت تراز دوطرفه تهیه کن.",
        "cashflow_runway_check" => "با استفاده از get_financial_overview، list_recurring_bills، list_cheques و list_debts بررسی کن با نرخ هزینه فعلی دارایی من چند ماه دوام می‌آورد (Runway) و در ۳۰ روز آینده چه تعهدات، چک‌ها و اشتراک‌هایی پیش‌رو دارم.",
        other => return Err(CoreError::NotFound(format!("Prompt '{}' not found", other))),
    };
    Ok(json!({
        "description": name,
        "messages": [
            {
                "role": "user",
                "content": { "type": "text", "text": prompt_text }
            }
        ]
    }))
}

pub fn execute_tool(
    engine: &LedgerEngine,
    actor: &ActorContext,
    tool_name: &str,
    mut args: Value,
) -> CoreResult<Value> {
    if !is_tool_allowed_for_edition(tool_name, engine.edition()) {
        return Err(CoreError::NotFound(format!(
            "ابزار '{}' در اپلیکیشن {} فعال نیست",
            tool_name,
            engine.edition().app_name_fa()
        )));
    }
    if args.is_null() {
        args = json!({});
    }
    let reason = args
        .get("reason")
        .and_then(|v| v.as_str())
        .map(String::from);

    match tool_name {
        "get_financial_overview" => Ok(json!(engine.get_overview()?)),
        "list_accounts" => {
            let inc = args.get("include_archived").and_then(|v| v.as_bool()).unwrap_or(false);
            Ok(json!(engine.list_accounts(inc)?))
        }
        "create_account" => Ok(json!(engine.execute_or_propose(actor, "create_account", args, reason)?)),
        "list_categories" => {
            let kind = args.get("kind").and_then(|v| v.as_str());
            Ok(json!(engine.list_categories(kind)?))
        }
        "list_transactions" => {
            let filter: TransactionFilter = serde_json::from_value(args).unwrap_or_default();
            Ok(json!(engine.list_transactions(filter)?))
        }
        "record_transaction" => Ok(json!(engine.execute_or_propose(actor, "record_transaction", args, reason)?)),
        "transfer_funds" => Ok(json!(engine.execute_or_propose(actor, "transfer_funds", args, reason)?)),
        "parse_persian_transaction" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!(engine.parse_persian(text)?))
        }
        "list_clients" => Ok(json!(engine.list_clients()?)),
        "create_client" => Ok(json!(engine.execute_or_propose(actor, "create_client", args, reason)?)),
        "list_projects" => {
            let status = args.get("status").and_then(|v| v.as_str());
            Ok(json!(engine.list_projects(status)?))
        }
        "create_project" => Ok(json!(engine.execute_or_propose(actor, "create_project", args, reason)?)),
        "update_project" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let pid = args
                .get("project_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("project_id الزامی است".into()))?
                .to_string();
            let inp: UpdateProjectInput = serde_json::from_value(args)?;
            Ok(json!(engine.update_project(&pid, inp, actor)?))
        }
        "list_invoices" => {
            let status = args.get("status").and_then(|v| v.as_str());
            Ok(json!(engine.list_invoices(status)?))
        }
        "create_invoice" => Ok(json!(engine.execute_or_propose(actor, "create_invoice", args, reason)?)),
        "mark_invoice_paid" => Ok(json!(engine.execute_or_propose(actor, "mark_invoice_paid", args, reason)?)),
        "list_budgets" => {
            let jm = args.get("jalali_month").and_then(|v| v.as_str());
            Ok(json!(engine.list_budgets(jm)?))
        }
        "set_budget" => Ok(json!(engine.execute_or_propose(actor, "set_budget", args, reason)?)),
        "list_debts" => Ok(json!(engine.list_debts()?)),
        "create_debt" => Ok(json!(engine.execute_or_propose(actor, "create_debt", args, reason)?)),
        "list_recurring_bills" => Ok(json!(engine.list_recurring()?)),
        "list_savings_goals" => Ok(json!(engine.list_goals()?)),
        "list_proposals" => {
            let st = args.get("status").and_then(|v| v.as_str());
            Ok(json!(engine.list_proposals(st)?))
        }
        "get_exchange_rates" => Ok(json!(engine.list_exchange_rates()?)),
        "update_transaction" => Ok(json!(engine.execute_or_propose(actor, "update_transaction", args, reason)?)),
        "parse_bank_sms_bulk" => {
            let text = args.get("text").and_then(|v| v.as_str()).unwrap_or("");
            Ok(json!(engine.parse_bank_sms_bulk(text)?))
        }
        "import_transactions_batch" => {
            let items: Vec<crate::models::CreateTransactionInput> = serde_json::from_value(
                args.get("items").cloned().unwrap_or_else(|| json!([])),
            )?;
            engine.import_transactions_batch(items, actor, reason)
        }
        "get_financial_insights" => Ok(json!(engine.get_insights()?)),
        "get_freelance_analytics" => Ok(json!(engine.get_freelance_analytics()?)),
        "simulate_cashflow_forecast" => {
            let req: crate::insights::ForecastRequest = serde_json::from_value(args).unwrap_or(crate::insights::ForecastRequest {
                months: 6,
                extra_monthly_income_irt: 0.0,
                expense_reduction_percent: 0.0,
                include_open_invoices: true,
            });
            Ok(json!(engine.simulate_forecast(req)?))
        }
        "list_import_batches" => Ok(json!(engine.list_import_batches()?)),
        "list_import_items" => {
            let bid = args
                .get("batch_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("batch_id الزامی است".into()))?;
            Ok(json!(engine.list_import_items(bid)?))
        }
        "commit_import_batch" => {
            let bid = args
                .get("batch_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("batch_id الزامی است".into()))?;
            let ids = args.get("item_ids").and_then(|v| v.as_array()).map(|arr| {
                arr.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect::<Vec<_>>()
            });
            engine.commit_import_batch(bid, ids, actor)
        }
        "get_personal_daily_summary" => Ok(json!(engine.get_personal_summary()?)),
        "list_cheques" => {
            let st = args.get("status").and_then(|v| v.as_str());
            Ok(json!(engine.list_cheques(st)?))
        }
        "create_cheque" => Ok(json!(engine.execute_or_propose(actor, "create_cheque", args, reason)?)),
        "clear_cheque" => Ok(json!(engine.execute_or_propose(actor, "clear_cheque", args, reason)?)),
        "get_month_comparison" => Ok(json!(engine.get_month_comparison()?)),
        "record_split_expense" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: SplitExpenseInput = serde_json::from_value(args)?;
            engine.record_split_expense(inp, actor)
        }
        "list_project_milestones" => {
            let pid = args.get("project_id").and_then(|v| v.as_str());
            Ok(json!(engine.list_milestones(pid)?))
        }
        "create_project_milestone" => Ok(json!(engine.execute_or_propose(actor, "create_milestone", args, reason)?)),
        "pay_project_milestone" => Ok(json!(engine.execute_or_propose(actor, "pay_milestone", args, reason)?)),
        "get_project_profitability" => Ok(json!(engine.get_project_profitability()?)),
        // Pro Double-Entry Accounting tools
        "get_trial_balance" => Ok(json!(engine.get_trial_balance()?)),
        "get_income_statement" => {
            let from_d = args.get("from_date").and_then(|v| v.as_str());
            let to_d = args.get("to_date").and_then(|v| v.as_str());
            Ok(json!(engine.get_income_statement(from_d, to_d)?))
        }
        "get_balance_sheet" => Ok(json!(engine.get_balance_sheet()?)),
        "list_journal_entries" => {
            let lim = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(50);
            Ok(json!(engine.list_journal_entries(lim)?))
        }
        "get_ledger_integrity" => Ok(json!(engine.get_ledger_integrity()?)),
        "reconcile_account" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: ReconcileAccountInput = serde_json::from_value(args)?;
            Ok(json!(engine.reconcile_account(inp, actor)?))
        }
        // Nero Business ERP tools
        "get_business_summary" => Ok(json!(engine.get_business_summary()?)),
        "list_products" => {
            let q = args.get("query").and_then(|v| v.as_str());
            let low = args.get("low_stock_only").and_then(|v| v.as_bool()).unwrap_or(false);
            Ok(json!(engine.list_products(q, low)?))
        }
        "create_product" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateProductInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_product(inp, actor)?))
        }
        "adjust_stock" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: AdjustStockInput = serde_json::from_value(args)?;
            Ok(json!(engine.adjust_stock(inp, actor)?))
        }
        "list_stock_movements" => {
            let pid = args.get("product_id").and_then(|v| v.as_str());
            let lim = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(60);
            Ok(json!(engine.list_stock_movements(pid, lim)?))
        }
        "list_parties" => {
            let k = args.get("kind").and_then(|v| v.as_str());
            Ok(json!(engine.list_parties(k)?))
        }
        "create_party" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreatePartyInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_party(inp, actor)?))
        }
        "settle_party_balance" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let pid = args
                .get("party_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("party_id الزامی است".into()))?
                .to_string();
            let inp: SettlePartyInput = serde_json::from_value(args)?;
            engine.settle_party_balance(&pid, inp, actor)
        }
        "list_business_invoices" => {
            let k = args.get("kind").and_then(|v| v.as_str());
            let lim = args.get("limit").and_then(|v| v.as_i64()).unwrap_or(50);
            Ok(json!(engine.list_business_invoices(k, lim)?))
        }
        "create_business_invoice" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateBusinessInvoiceInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_business_invoice(inp, actor)?))
        }
        "get_cash_flow_statement" => {
            let from_d = args.get("from_date").and_then(|v| v.as_str());
            let to_d = args.get("to_date").and_then(|v| v.as_str());
            Ok(json!(engine.get_cash_flow_statement(from_d, to_d)?))
        }
        // Nero Corporate ERP tools
        "get_corporate_summary" => Ok(json!(engine.get_corporate_summary()?)),
        "list_cost_centers" => Ok(json!(engine.list_cost_centers()?)),
        "create_cost_center" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateCostCenterInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_cost_center(inp, actor)?))
        }
        "get_cost_center_report" => {
            let jm = args.get("jalali_month").and_then(|v| v.as_str());
            Ok(json!(engine.get_cost_center_report(jm)?))
        }
        "list_employees" => {
            let inc = args.get("include_inactive").and_then(|v| v.as_bool()).unwrap_or(false);
            Ok(json!(engine.list_employees(inc)?))
        }
        "create_employee" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateEmployeeInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_employee(inp, actor)?))
        }
        "list_payroll_runs" => Ok(json!(engine.list_payroll_runs()?)),
        "run_monthly_payroll" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: RunPayrollInput = serde_json::from_value(args)?;
            Ok(json!(engine.run_monthly_payroll(inp, actor)?))
        }
        "list_fixed_assets" => Ok(json!(engine.list_fixed_assets()?)),
        "create_fixed_asset" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateFixedAssetInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_fixed_asset(inp, actor)?))
        }
        "run_monthly_depreciation" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let jm = args.get("jalali_month").and_then(|v| v.as_str());
            Ok(json!(engine.run_monthly_depreciation(jm, actor)?))
        }
        "list_petty_cash_funds" => Ok(json!(engine.list_petty_cash_funds()?)),
        "create_petty_cash_voucher" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreatePettyCashVoucherInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_petty_cash_voucher(inp, actor)?))
        }
        "review_petty_cash_voucher" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let vid = args
                .get("voucher_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("voucher_id الزامی است".into()))?;
            let approve = args.get("approve").and_then(|v| v.as_bool()).unwrap_or(true);
            Ok(json!(engine.review_petty_cash_voucher(vid, approve, actor)?))
        }
        "list_shareholders" => Ok(json!(engine.list_shareholders()?)),
        "get_quarterly_tax_report" => {
            let from_d = args.get("from_date").and_then(|v| v.as_str());
            let to_d = args.get("to_date").and_then(|v| v.as_str());
            Ok(json!(engine.get_quarterly_tax_report(from_d, to_d)?))
        }
        "close_fiscal_year" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CloseFiscalYearInput = serde_json::from_value(args)?;
            Ok(json!(engine.close_fiscal_year(inp, actor)?))
        }
        // v3.1.0 Iranian National Accounting Standards tools
        "get_iranian_standards_compliance" => Ok(json!(engine.get_iranian_standards_compliance()?)),
        "post_inventory_lcnrv_adjustment" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let dt = args.get("as_of_date").and_then(|v| v.as_str());
            Ok(json!(engine.post_inventory_lcnrv_adjustment(dt, actor)?))
        }
        "run_fx_revaluation" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let dt = args.get("entry_date").and_then(|v| v.as_str());
            Ok(json!(engine.run_fx_revaluation(dt, actor)?))
        }
        "post_severance_accrual" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let dt = args.get("as_of_date").and_then(|v| v.as_str());
            Ok(json!(engine.post_severance_accrual(dt, actor)?))
        }
        "post_corporate_tax_provision" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let f = args.get("from_date").and_then(|v| v.as_str());
            let d = args.get("as_of_date").and_then(|v| v.as_str());
            let r = args.get("tax_rate_percent").and_then(|v| v.as_f64());
            Ok(json!(engine.post_corporate_tax_provision(f, d, r, actor)?))
        }
        "list_revenue_contracts" => Ok(json!(engine.list_revenue_contracts()?)),
        "create_revenue_contract" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: CreateRevenueContractInput = serde_json::from_value(args)?;
            Ok(json!(engine.create_revenue_contract(inp, actor)?))
        }
        "satisfy_contract_obligation" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let oid = args
                .get("obligation_id")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("obligation_id الزامی است".into()))?
                .to_string();
            let inp: SatisfyObligationInput = serde_json::from_value(args)?;
            Ok(json!(engine.satisfy_contract_obligation(&oid, inp, actor)?))
        }
        "recognize_lease_rou_asset" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: RecognizeLeaseInput = serde_json::from_value(args)?;
            Ok(json!(engine.recognize_lease_rou_asset(inp, actor)?))
        }
        // v4.0.0 Workbenches
        "auto_reconcile_bank_statement" => {
            if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            let inp: AutoReconcileInput = serde_json::from_value(args)?;
            Ok(json!(engine.auto_reconcile_bank_statement(inp, actor)?))
        }
        "calculate_check_rasgiri" => {
            let inp: RasGiriInput = serde_json::from_value(args)?;
            Ok(json!(engine.calculate_check_rasgiri(inp)?))
        }
        "estimate_freelance_art131_tax" => {
            let jy = args.get("jalali_year").and_then(|v| v.as_i64()).map(|y| y as i32);
            let ex = args.get("custom_exemption_irt").and_then(|v| v.as_f64());
            Ok(json!(engine.estimate_freelance_art131_tax(jy, ex)?))
        }
        "compute_vat_pro_rata_return" => {
            let inp: VatReturnInput = serde_json::from_value(args).unwrap_or_default();
            if inp.post_closing_voucher.unwrap_or(false)
                && !actor.is_human
                && actor.policy == crate::models::AgentPolicy::ReadOnly
            {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            Ok(json!(engine.compute_vat_pro_rata_return(inp, actor)?))
        }
        "calculate_std44_lease_schedule" => {
            let inp: LeaseScheduleInput = serde_json::from_value(args)?;
            Ok(json!(engine.calculate_std44_lease_schedule(inp)?))
        }
        "test_asset_impairment_std32" => {
            let inp: AssetImpairmentInput = serde_json::from_value(args)?;
            if inp.post_voucher.unwrap_or(false)
                && !actor.is_human
                && actor.policy == crate::models::AgentPolicy::ReadOnly
            {
                return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
            }
            Ok(json!(engine.test_asset_impairment_std32(inp, actor)?))
        }
        "get_personal_portfolio" => Ok(json!(engine.get_personal_portfolio()?)),
        "run_forensic_audit" => Ok(json!(engine.run_forensic_audit()?)),
        "validate_iranian_identifier" => {
            let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("auto");
            let value = args
                .get("value")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("مقدار value برای اعتبارسنجی الزامی است".into()))?;
            Ok(json!(crate::iran_validators::validate_iranian_identifier(kind, value)))
        }
        "eval_financial_expression" => {
            let expr = args
                .get("expr")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("عبارت expr الزامی است".into()))?;
            Ok(json!(crate::exact_math::eval_financial_expr(expr)?))
        }
        "manage_auto_rules" => {
            let action = args.get("action").and_then(|v| v.as_str()).unwrap_or("list");
            match action {
                "list" => Ok(json!(engine.list_auto_rules()?)),
                "upsert" => {
                    if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                        return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
                    }
                    let inp: UpsertAutoRuleInput = serde_json::from_value(args)?;
                    Ok(json!(engine.upsert_auto_rule(inp, actor)?))
                }
                "delete" => {
                    if !actor.is_human && actor.policy == crate::models::AgentPolicy::ReadOnly {
                        return Err(CoreError::Forbidden("ایجنت فقط دسترسی خواندن دارد".into()));
                    }
                    let rid = args
                        .get("rule_id")
                        .and_then(|v| v.as_str())
                        .ok_or_else(|| CoreError::Validation("rule_id برای حذف الزامی است".into()))?;
                    engine.delete_auto_rule(rid, actor)?;
                    Ok(json!({ "ok": true, "deleted_id": rid }))
                }
                _ => Err(CoreError::Validation("action باید یکی از list، upsert یا delete باشد".into())),
            }
        }
        "detect_recurring_patterns" => Ok(json!(engine.detect_recurring_patterns()?)),
        "classify_transaction_smart" => {
            let text = args
                .get("text")
                .and_then(|v| v.as_str())
                .ok_or_else(|| CoreError::Validation("متن text الزامی است".into()))?;
            let kind = args.get("kind").and_then(|v| v.as_str()).unwrap_or("expense");
            let amt = args.get("amount_irt").and_then(|v| v.as_f64());
            Ok(json!(engine.classify_transaction_smart(text, kind, amt)?))
        }
        "calculate_xirr" => {
            let events: Vec<crate::exact_math::CashflowEvent> = serde_json::from_value(
                args.get("events").cloned().unwrap_or_else(|| json!([])),
            )?;
            Ok(json!(crate::exact_math::calculate_xirr(&events)?))
        }
        "optimize_debt_payoff" => {
            let inp: crate::exact_math::DebtOptimizeInput = serde_json::from_value(args)?;
            Ok(json!(engine.optimize_open_debts(inp)?))
        }
        "get_inventory_optimization" => {
            let lead = args.get("lead_time_days").and_then(|v| v.as_f64());
            let ord = args.get("ordering_cost_irt").and_then(|v| v.as_f64());
            let hold = args.get("holding_cost_pct").and_then(|v| v.as_f64());
            Ok(json!(engine.get_inventory_optimization(lead, ord, hold)?))
        }
        other => Err(CoreError::NotFound(format!("ابزار '{}' یافت نشد", other))),
    }
}

/// Convert canonical tools into OpenAI/Ollama/OpenRouter tool schema format
pub fn openai_tool_definitions() -> Vec<Value> {
    openai_tool_definitions_for_edition(AppEdition::Freelance)
}

pub fn openai_tool_definitions_for_edition(edition: AppEdition) -> Vec<Value> {
    list_tools_for_edition(edition)
        .into_iter()
        .map(|t| {
            json!({
                "type": "function",
                "function": {
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.input_schema
                }
            })
        })
        .collect()
}
