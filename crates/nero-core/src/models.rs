use serde::{Deserialize, Serialize};
use serde_json::Value;

pub fn round_money(amount: f64, currency: &str) -> f64 {
    match currency.to_uppercase().as_str() {
        "IRT" | "IRR" => amount.round(),
        _ => (amount * 100.0).round() / 100.0,
    }
}

pub fn normalize_currency(currency: &str) -> String {
    match currency.trim().to_uppercase().as_str() {
        "" | "IRT" | "TOMAN" | "تومان" | "تومن" => "IRT".to_string(),
        "IRR" | "RIAL" | "ریال" => "IRR".to_string(),
        "USD" | "$" | "دلار" => "USD".to_string(),
        "USDT" | "تتر" => "USDT".to_string(),
        "EUR" | "€" | "یورو" => "EUR".to_string(),
        "AED" | "درهم" => "AED".to_string(),
        other => other.to_string(),
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Account {
    pub id: String,
    pub name: String,
    pub account_type: String, // bank_card, cash, crypto, fx, savings
    pub currency: String,     // IRT, USD, USDT, EUR, AED
    pub balance: f64,
    pub balance_irt: f64,
    pub bank_name: Option<String>,
    pub card_number: Option<String>,
    pub sheba: Option<String>,
    pub color: String,
    pub icon: String,
    pub is_default: bool,
    pub is_archived: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAccountInput {
    pub name: String,
    #[serde(default = "default_account_type")]
    pub account_type: String,
    #[serde(default = "default_irt")]
    pub currency: String,
    #[serde(default)]
    pub initial_balance: f64,
    pub bank_name: Option<String>,
    pub card_number: Option<String>,
    pub sheba: Option<String>,
    #[serde(default = "default_card_color")]
    pub color: String,
    #[serde(default = "default_card_icon")]
    pub icon: String,
    #[serde(default)]
    pub is_default: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateAccountInput {
    pub name: Option<String>,
    pub bank_name: Option<String>,
    pub card_number: Option<String>,
    pub sheba: Option<String>,
    pub color: Option<String>,
    pub icon: Option<String>,
    pub is_default: Option<bool>,
    pub is_archived: Option<bool>,
}

fn default_account_type() -> String {
    "bank_card".to_string()
}
fn default_irt() -> String {
    "IRT".to_string()
}
fn default_card_color() -> String {
    "indigo".to_string()
}
fn default_card_icon() -> String {
    "credit-card".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Category {
    pub id: String,
    pub name: String,
    pub kind: String, // income, expense
    pub icon: String,
    pub color: String,
    pub is_system: bool,
    pub sort_order: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCategoryInput {
    pub name: String,
    pub kind: String,
    #[serde(default = "default_cat_icon")]
    pub icon: String,
    #[serde(default = "default_cat_color")]
    pub color: String,
}
fn default_cat_icon() -> String {
    "tag".to_string()
}
fn default_cat_color() -> String {
    "#6366F1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Transaction {
    pub id: String,
    pub kind: String, // income, expense, transfer
    pub amount: f64,
    pub currency: String,
    pub amount_irt: f64,
    pub account_id: String,
    pub account_name: Option<String>,
    pub to_account_id: Option<String>,
    pub to_account_name: Option<String>,
    pub to_amount: Option<f64>,
    pub exchange_rate: f64,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub category_icon: Option<String>,
    pub category_color: Option<String>,
    pub project_id: Option<String>,
    pub project_title: Option<String>,
    pub client_id: Option<String>,
    pub client_name: Option<String>,
    pub invoice_id: Option<String>,
    pub debt_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    #[serde(default)]
    pub cost_center_name: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub tags: Vec<String>,
    pub occurred_at: String, // YYYY-MM-DD
    pub jalali_date: String, // YYYY/MM/DD
    pub source: String,      // human_ui, ai_copilot, mcp_agent, rest_api, recurring
    pub actor_name: String,
    pub idempotency_key: Option<String>,
    #[serde(default)]
    pub is_reconciled: bool,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateTransactionInput {
    pub kind: String, // income, expense
    pub amount: f64,
    pub account_id: String,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    pub invoice_id: Option<String>,
    pub debt_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    pub occurred_at: Option<String>, // ISO YYYY-MM-DD or Jalali YYYY/MM/DD
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferInput {
    pub from_account_id: String,
    pub to_account_id: String,
    pub amount: f64,
    pub to_amount: Option<f64>, // Optional override for cross-currency transfers
    pub title: Option<String>,
    pub notes: Option<String>,
    pub occurred_at: Option<String>,
    pub idempotency_key: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TransactionFilter {
    pub kind: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    pub source: Option<String>,
    pub jalali_month: Option<String>, // e.g. 1405/09
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub search: Option<String>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Client {
    pub id: String,
    pub name: String,
    pub company: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub telegram: Option<String>,
    pub notes: Option<String>,
    pub projects_count: i64,
    pub total_billed_irt: f64,
    pub total_paid_irt: f64,
    pub outstanding_irt: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateClientInput {
    pub name: String,
    pub company: Option<String>,
    pub email: Option<String>,
    pub phone: Option<String>,
    pub telegram: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub client_id: String,
    pub client_name: String,
    pub title: String,
    pub description: Option<String>,
    pub pricing_type: String, // fixed, hourly
    pub contract_amount: f64,
    pub currency: String,
    pub contract_amount_irt: f64,
    pub hourly_rate: Option<f64>,
    pub logged_hours: f64,
    pub status: String, // lead, active, review, completed, paused
    pub progress: i32,
    pub start_date: String,
    pub due_date: Option<String>,
    pub jalali_start_date: String,
    pub jalali_due_date: Option<String>,
    pub received_amount: f64,
    pub remaining_amount: f64,
    pub tags: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProjectInput {
    pub client_id: String,
    pub title: String,
    pub description: Option<String>,
    #[serde(default = "default_fixed")]
    pub pricing_type: String,
    pub contract_amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub hourly_rate: Option<f64>,
    #[serde(default = "default_active")]
    pub status: String,
    #[serde(default)]
    pub progress: i32,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProjectInput {
    pub title: Option<String>,
    pub description: Option<String>,
    pub contract_amount: Option<f64>,
    pub hourly_rate: Option<f64>,
    pub logged_hours: Option<f64>,
    pub status: Option<String>,
    pub progress: Option<i32>,
    pub due_date: Option<String>,
    pub tags: Option<Vec<String>>,
}

fn default_fixed() -> String {
    "fixed".to_string()
}
fn default_active() -> String {
    "active".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InvoiceItem {
    pub description: String,
    pub quantity: f64,
    pub unit_price: f64,
    #[serde(default)]
    pub total: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub invoice_number: String,
    pub client_id: String,
    pub client_name: String,
    pub project_id: Option<String>,
    pub project_title: Option<String>,
    pub title: String,
    pub currency: String,
    pub items: Vec<InvoiceItem>,
    pub subtotal: f64,
    pub discount: f64,
    pub tax_percent: f64,
    pub tax_amount: f64,
    pub total: f64,
    pub paid_amount: f64,
    pub remaining_amount: f64,
    pub status: String, // draft, sent, partial, paid, overdue
    pub issue_date: String,
    pub due_date: String,
    pub jalali_issue_date: String,
    pub jalali_due_date: String,
    pub notes: Option<String>,
    pub payment_info: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateInvoiceInput {
    pub client_id: String,
    pub project_id: Option<String>,
    pub title: String,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub items: Vec<InvoiceItem>,
    #[serde(default)]
    pub discount: f64,
    #[serde(default)]
    pub tax_percent: f64,
    #[serde(default = "default_sent")]
    pub status: String,
    pub issue_date: Option<String>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
    pub payment_info: Option<String>,
}

fn default_sent() -> String {
    "sent".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayInvoiceInput {
    pub invoice_id: String,
    pub account_id: String,
    pub amount: Option<f64>, // defaults to remaining amount
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Budget {
    pub id: String,
    pub category_id: String,
    pub category_name: String,
    pub category_icon: String,
    pub category_color: String,
    pub jalali_month: String,
    pub limit_amount: f64,
    pub currency: String,
    pub spent_amount: f64,
    pub remaining_amount: f64,
    pub percent_used: f64,
    pub status: String, // ok, warning, exceeded
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetBudgetInput {
    pub category_id: String,
    pub jalali_month: Option<String>,
    pub limit_amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavingsGoal {
    pub id: String,
    pub title: String,
    pub target_amount: f64,
    pub current_amount: f64,
    pub currency: String,
    pub target_date: Option<String>,
    pub jalali_target_date: Option<String>,
    pub color: String,
    pub icon: String,
    pub notes: Option<String>,
    pub percent_complete: f64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateGoalInput {
    pub title: String,
    pub target_amount: f64,
    #[serde(default)]
    pub current_amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub target_date: Option<String>,
    #[serde(default = "default_goal_color")]
    pub color: String,
    #[serde(default = "default_goal_icon")]
    pub icon: String,
    pub notes: Option<String>,
}
fn default_goal_color() -> String {
    "#10B981".to_string()
}
fn default_goal_icon() -> String {
    "target".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Debt {
    pub id: String,
    pub kind: String, // receivable (طلب), payable (بدهی)
    pub person_name: String,
    pub title: String,
    pub total_amount: f64,
    pub paid_amount: f64,
    pub remaining_amount: f64,
    pub currency: String,
    pub due_date: Option<String>,
    pub jalali_due_date: Option<String>,
    pub status: String, // open, partial, settled
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateDebtInput {
    pub kind: String, // receivable, payable
    pub person_name: String,
    pub title: String,
    pub total_amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub due_date: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DebtPaymentInput {
    pub debt_id: String,
    pub account_id: String,
    pub amount: f64,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecurringBill {
    pub id: String,
    pub title: String,
    pub kind: String, // expense, income
    pub amount: f64,
    pub currency: String,
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub frequency: String, // monthly, yearly, weekly
    pub day_of_month: i32,
    pub next_due_date: String,
    pub jalali_next_due_date: String,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRecurringInput {
    pub title: String,
    #[serde(default = "default_expense")]
    pub kind: String,
    pub amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    #[serde(default = "default_monthly")]
    pub frequency: String,
    #[serde(default = "default_day")]
    pub day_of_month: i32,
    pub next_due_date: Option<String>,
    pub notes: Option<String>,
}
fn default_expense() -> String {
    "expense".to_string()
}
fn default_monthly() -> String {
    "monthly".to_string()
}
fn default_day() -> i32 {
    1
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExchangeRate {
    pub currency: String,
    pub rate_to_irt: f64,
    pub updated_at: String,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPolicy {
    ReadOnly,
    ProposeOnly,
    AutoUnderLimit,
    FullAccess,
}

impl AgentPolicy {
    pub fn as_str(&self) -> &'static str {
        match self {
            AgentPolicy::ReadOnly => "read_only",
            AgentPolicy::ProposeOnly => "propose_only",
            AgentPolicy::AutoUnderLimit => "auto_under_limit",
            AgentPolicy::FullAccess => "full_access",
        }
    }

    pub fn from_str_safe(s: &str) -> Self {
        match s {
            "read_only" => AgentPolicy::ReadOnly,
            "propose_only" => AgentPolicy::ProposeOnly,
            "auto_under_limit" => AgentPolicy::AutoUnderLimit,
            "full_access" => AgentPolicy::FullAccess,
            _ => AgentPolicy::ProposeOnly,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentKey {
    pub id: String,
    pub name: String,
    pub key_prefix: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub raw_key: Option<String>,
    pub policy: AgentPolicy,
    pub auto_limit_irt: f64,
    pub is_active: bool,
    pub last_used_at: Option<String>,
    pub request_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateAgentKeyInput {
    pub name: String,
    #[serde(default = "default_policy")]
    pub policy: AgentPolicy,
    #[serde(default = "default_auto_limit")]
    pub auto_limit_irt: f64,
}
fn default_policy() -> AgentPolicy {
    AgentPolicy::ProposeOnly
}
fn default_auto_limit() -> f64 {
    2_000_000.0
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActorContext {
    pub is_human: bool,
    pub actor_name: String,
    pub source: String, // human_ui, ai_copilot, mcp_agent, rest_api
    pub agent_key_id: Option<String>,
    pub policy: AgentPolicy,
    pub auto_limit_irt: f64,
}

impl ActorContext {
    pub fn human() -> Self {
        Self {
            is_human: true,
            actor_name: "کاربر".to_string(),
            source: "human_ui".to_string(),
            agent_key_id: None,
            policy: AgentPolicy::FullAccess,
            auto_limit_irt: f64::MAX,
        }
    }

    pub fn ai_copilot(policy: AgentPolicy, auto_limit_irt: f64) -> Self {
        Self {
            is_human: false,
            actor_name: "دستیار هوشمند نِرو".to_string(),
            source: "ai_copilot".to_string(),
            agent_key_id: None,
            policy,
            auto_limit_irt,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentProposal {
    pub id: String,
    pub agent_key_id: Option<String>,
    pub agent_name: String,
    pub source: String,
    pub action_type: String,
    pub summary_fa: String,
    pub reason: Option<String>,
    pub payload: Value,
    pub estimated_amount_irt: f64,
    pub status: String, // pending, approved, rejected
    pub executed_result: Option<Value>,
    pub reviewed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "execution_status", rename_all = "snake_case")]
pub enum ActionOutcome {
    Executed {
        result: Value,
        summary_fa: String,
    },
    Proposed {
        proposal: AgentProposal,
        message_fa: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WebhookConfig {
    pub id: String,
    pub name: String,
    pub url: String,
    pub events: Vec<String>,
    pub secret: Option<String>,
    pub is_active: bool,
    pub last_status: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateWebhookInput {
    pub name: String,
    pub url: String,
    #[serde(default)]
    pub events: Vec<String>,
    pub secret: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLogEntry {
    pub id: String,
    pub actor_type: String,
    pub actor_name: String,
    pub action: String,
    pub entity_type: String,
    pub entity_id: Option<String>,
    pub summary: String,
    pub details: Option<Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderConfig {
    pub id: String,
    pub name: String,
    pub provider_type: String, // ollama, lm_studio, openrouter, openai_compat, anthropic, gemini
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub is_default: bool,
    pub temperature: f32,
    pub max_tokens: u32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveAiProviderInput {
    pub id: Option<String>,
    pub name: String,
    pub provider_type: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    #[serde(default)]
    pub is_default: bool,
    #[serde(default = "default_temp")]
    pub temperature: f32,
    #[serde(default = "default_max_tokens")]
    pub max_tokens: u32,
}
fn default_temp() -> f32 {
    0.2
}
fn default_max_tokens() -> u32 {
    2048
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub theme: String, // dark, light, system
    pub currency_display: String, // IRT, IRR
    pub persian_digits: bool,
    #[serde(default = "default_workspace_mode")]
    pub workspace_mode: String, // personal, freelance
    #[serde(default)]
    pub show_developer_hub: bool,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub monthly_spending_goal_irt: f64,
    pub freelancer_name: String,
    pub freelancer_title: String,
    pub freelancer_phone: String,
    pub freelancer_email: String,
    pub default_payment_info: String,
    pub default_agent_policy: AgentPolicy,
    pub default_agent_auto_limit_irt: f64,
    pub api_port: u16,
    #[serde(default)]
    pub fiscal_lock_date: Option<String>,
    #[serde(default = "default_vat_pct")]
    pub default_vat_percent: f64,
    #[serde(default)]
    pub business_name: String,
    #[serde(default)]
    pub business_national_id: String,
    #[serde(default)]
    pub business_economic_code: String,
    #[serde(default)]
    pub business_address: String,
}

fn default_vat_pct() -> f64 {
    10.0
}

fn default_workspace_mode() -> String {
    "personal".to_string()
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: "dark".to_string(),
            currency_display: "IRT".to_string(),
            persian_digits: true,
            workspace_mode: "personal".to_string(),
            show_developer_hub: false,
            onboarding_completed: false,
            monthly_spending_goal_irt: 0.0,
            freelancer_name: "کاربر نِرو حساب".to_string(),
            freelancer_title: "مدیریت مالی شخصی و هوشمند".to_string(),
            freelancer_phone: "0912-000-0000".to_string(),
            freelancer_email: "user@nero.studio".to_string(),
            default_payment_info: "کارت بلوبانک: ۶۲۱۹-۸۶۱۹-۴۴۱۰-۸۸۲۱".to_string(),
            default_agent_policy: AgentPolicy::ProposeOnly,
            default_agent_auto_limit_irt: 2_000_000.0,
            api_port: 4780,
            fiscal_lock_date: None,
            default_vat_percent: 10.0,
            business_name: "فروشگاه و کسب‌وکار نِرو".to_string(),
            business_national_id: "".to_string(),
            business_economic_code: "".to_string(),
            business_address: "تهران".to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyCalendarPoint {
    pub day: u32,
    pub jalali_date: String,
    pub iso_date: String,
    pub income_irt: f64,
    pub expense_irt: f64,
    pub tx_count: i64,
    pub intensity: u8, // 0..4 heatmap level
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalSummary {
    pub jalali_year: i32,
    pub jalali_month: u32,
    pub month_name: String,
    pub days_in_month: u32,
    pub current_day: u32,
    pub days_remaining: u32,
    pub today_spent_irt: f64,
    pub today_income_irt: f64,
    pub monthly_budget_cap_irt: f64,
    pub monthly_spent_irt: f64,
    pub upcoming_bills_irt: f64,
    #[serde(default)]
    pub upcoming_cheques_irt: f64,
    pub safe_to_spend_total_irt: f64,
    pub safe_to_spend_today_irt: f64,
    pub safe_to_spend_status: String, // comfortable, caution, tight
    pub daily_calendar: Vec<DailyCalendarPoint>,
    pub upcoming_bills: Vec<RecurringBill>,
    pub goals: Vec<SavingsGoal>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthlyPoint {
    pub jalali_month: String,
    pub month_name: String,
    pub income_irt: f64,
    pub expense_irt: f64,
    pub net_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CategoryBreakdownItem {
    pub category_id: String,
    pub category_name: String,
    pub category_icon: String,
    pub category_color: String,
    pub total_irt: f64,
    pub percent: f64,
    pub tx_count: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinancialOverview {
    pub current_jalali_date: String,
    pub current_jalali_month: String,
    pub current_month_name: String,
    pub total_net_worth_irt: f64,
    pub total_net_worth_usd: f64,
    pub usd_rate_irt: f64,
    pub liquid_irt: f64,
    pub fx_crypto_irt: f64,
    pub monthly_income_irt: f64,
    pub monthly_expense_irt: f64,
    pub monthly_net_irt: f64,
    pub savings_rate_percent: f64,
    pub active_projects_count: i64,
    pub freelance_outstanding_irt: f64,
    pub overdue_invoices_count: i64,
    pub total_receivables_irt: f64,
    pub total_payables_irt: f64,
    pub pending_proposals_count: i64,
    pub runway_months: f64,
    pub monthly_trend: Vec<MonthlyPoint>,
    pub expense_breakdown: Vec<CategoryBreakdownItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParsedPersianTx {
    pub raw_text: String,
    pub kind: String, // income, expense, transfer
    pub amount: Option<f64>,
    pub currency: String,
    pub title: String,
    pub account_hint: Option<String>,
    pub to_account_hint: Option<String>,
    pub matched_account_id: Option<String>,
    pub matched_to_account_id: Option<String>,
    pub matched_category_id: Option<String>,
    pub matched_category_name: Option<String>,
    pub confidence: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateTransactionInput {
    pub amount: Option<f64>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub client_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub tags: Option<Vec<String>>,
    pub occurred_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiThread {
    pub id: String,
    pub title: String,
    pub provider_id: Option<String>,
    pub message_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StoredAiMessage {
    pub id: String,
    pub thread_id: String,
    pub role: String,
    pub content: String,
    pub model: Option<String>,
    pub provider_name: Option<String>,
    pub used_fallback: bool,
    pub tool_traces: Vec<Value>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreelanceAnalytics {
    pub total_projects: usize,
    pub active_projects: usize,
    pub completed_projects: usize,
    pub total_contract_value_irt: f64,
    pub total_collected_irt: f64,
    pub total_outstanding_irt: f64,
    pub collection_rate_percent: f64,
    pub total_logged_hours: f64,
    pub effective_hourly_rate_irt: f64,
    pub top_clients: Vec<Client>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportBatch {
    pub id: String,
    pub name: String,
    pub source_type: String, // mixed, images, file, sms
    pub status: String,      // staging, partial, committed
    pub total_items: i64,
    pub staged_items: i64,
    pub committed_items: i64,
    pub duplicate_items: i64,
    pub selected_income_irt: f64,
    pub selected_expense_irt: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportItem {
    pub id: String,
    pub batch_id: String,
    pub kind: String, // income, expense, transfer
    pub amount: f64,
    pub currency: String,
    pub original_unit: String, // IRT, IRR, USD, USDT...
    pub account_id: Option<String>,
    pub to_account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub occurred_at: String,
    pub jalali_date: String,
    pub source_file: Option<String>,
    pub source_preview: Option<String>, // optional tiny thumbnail data-url
    pub raw_excerpt: Option<String>,
    pub confidence: f32,
    pub is_duplicate: bool,
    pub duplicate_reason: Option<String>,
    pub is_selected: bool,
    pub status: String, // staged, committed, skipped
    pub committed_tx_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewImportItemInput {
    #[serde(default = "default_expense")]
    pub kind: String,
    pub amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    #[serde(default = "default_irt")]
    pub original_unit: String,
    pub account_id: Option<String>,
    pub to_account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub occurred_at: Option<String>,
    pub source_file: Option<String>,
    pub source_preview: Option<String>,
    pub raw_excerpt: Option<String>,
    #[serde(default = "default_conf")]
    pub confidence: f32,
}
fn default_conf() -> f32 {
    0.85
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateImportItemInput {
    pub kind: Option<String>,
    pub amount: Option<f64>,
    pub currency: Option<String>,
    pub account_id: Option<String>,
    pub to_account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub title: Option<String>,
    pub notes: Option<String>,
    pub occurred_at: Option<String>,
    pub is_selected: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BulkEditImportItemsInput {
    pub item_ids: Vec<String>,
    pub kind: Option<String>,
    pub account_id: Option<String>,
    pub category_id: Option<String>,
    pub project_id: Option<String>,
    pub is_selected: Option<bool>,
    pub divide_amount_by_10: Option<bool>,
    pub multiply_amount_by_10: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DomainEvent {
    pub event_type: String,
    pub summary_fa: String,
    pub actor: String,
    pub payload: Value,
    pub timestamp: String,
}

// =========================================================================
// IRANIAN SAYAD CHEQUES (PAYABLE & RECEIVABLE)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Cheque {
    pub id: String,
    pub kind: String, // payable, receivable
    pub sayad_id: Option<String>,
    pub bank_name: String,
    pub party_name: String,
    pub amount: f64,
    pub currency: String,
    pub due_date: String,
    pub jalali_due_date: String,
    pub days_until_due: i64,
    pub status: String, // pending, cleared, bounced, canceled
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub notes: Option<String>,
    pub cleared_tx_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateChequeInput {
    #[serde(default = "default_payable")]
    pub kind: String, // payable, receivable
    pub sayad_id: Option<String>,
    #[serde(default)]
    pub bank_name: String,
    pub party_name: String,
    pub amount: f64,
    #[serde(default = "default_irt")]
    pub currency: String,
    pub due_date: String,
    pub account_id: Option<String>,
    pub notes: Option<String>,
}
fn default_payable() -> String {
    "payable".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClearChequeInput {
    pub account_id: Option<String>,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

// =========================================================================
// PERSONAL SPLIT EXPENSE (DONG) & MONTH-OVER-MONTH COMPARISON
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitParticipantInput {
    pub name: String,
    pub share_amount: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SplitExpenseInput {
    pub title: String,
    pub total_amount: f64,
    pub my_share: f64,
    pub account_id: String,
    pub category_id: Option<String>,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
    pub participants: Vec<SplitParticipantInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MonthCategoryComparison {
    pub category_id: String,
    pub category_name: String,
    pub category_color: String,
    pub current_month_irt: f64,
    pub previous_month_irt: f64,
    pub delta_irt: f64,
    pub delta_percent: f64,
}

// =========================================================================
// FREELANCE PROJECT MILESTONES & PROFITABILITY ANALYTICS
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMilestone {
    pub id: String,
    pub project_id: String,
    pub project_title: String,
    pub title: String,
    pub amount: f64,
    pub currency: String,
    pub due_date: Option<String>,
    pub jalali_due_date: Option<String>,
    pub status: String, // pending, in_progress, delivered, paid
    pub sort_order: i32,
    pub invoice_id: Option<String>,
    pub tx_id: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateMilestoneInput {
    pub project_id: String,
    pub title: String,
    pub amount: f64,
    pub currency: Option<String>,
    pub due_date: Option<String>,
    #[serde(default)]
    pub sort_order: i32,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateMilestoneInput {
    pub title: Option<String>,
    pub amount: Option<f64>,
    pub due_date: Option<String>,
    pub status: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayMilestoneInput {
    pub account_id: String,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectProfitability {
    pub project_id: String,
    pub project_title: String,
    pub client_name: String,
    pub status: String,
    pub contract_irt: f64,
    pub received_irt: f64,
    pub direct_expenses_irt: f64,
    pub net_profit_irt: f64,
    pub profit_margin_percent: f64,
    pub logged_hours: f64,
    pub effective_hourly_irt: f64,
}

// =========================================================================
// v2.0.0 PROFESSIONAL DOUBLE-ENTRY ACCOUNTING MODELS (ALL 3 APPS)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GlAccount {
    pub code: String,
    pub name: String,
    pub account_class: String, // asset, liability, equity, revenue, cogs, expense
    pub normal_side: String,   // debit, credit
    pub is_system: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalLine {
    pub id: String,
    pub entry_id: String,
    pub gl_code: String,
    pub gl_name: String,
    pub account_id: Option<String>,
    pub party_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    pub description: String,
    pub debit_irt: f64,
    pub credit_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: String,
    pub entry_number: i64,
    pub entry_date: String,
    pub jalali_date: String,
    pub description: String,
    pub source_type: String,
    pub source_id: Option<String>,
    pub total_debit_irt: f64,
    pub total_credit_irt: f64,
    pub is_balanced: bool,
    pub actor_name: String,
    pub created_at: String,
    pub lines: Vec<JournalLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateJournalLineInput {
    pub gl_code: String,
    pub account_id: Option<String>,
    pub party_id: Option<String>,
    #[serde(default)]
    pub cost_center_id: Option<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub debit_irt: f64,
    #[serde(default)]
    pub credit_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateJournalEntryInput {
    pub entry_date: Option<String>,
    pub description: String,
    pub lines: Vec<CreateJournalLineInput>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialBalanceRow {
    pub gl_code: String,
    pub gl_name: String,
    pub account_class: String,
    pub normal_side: String,
    pub total_debit_irt: f64,
    pub total_credit_irt: f64,
    pub ending_debit_irt: f64,
    pub ending_credit_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrialBalanceReport {
    pub as_of_jalali: String,
    pub entry_count: i64,
    pub total_debit_irt: f64,
    pub total_credit_irt: f64,
    pub difference_irt: f64,
    pub is_balanced: bool,
    pub rows: Vec<TrialBalanceRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StatementLine {
    pub label: String,
    pub code: String,
    pub amount_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IncomeStatementReport {
    pub from_date: String,
    pub to_date: String,
    pub from_jalali: String,
    pub to_jalali: String,
    pub gross_revenue_irt: f64,
    pub sales_discounts_irt: f64,
    pub net_revenue_irt: f64,
    pub cogs_irt: f64,
    pub gross_profit_irt: f64,
    pub gross_margin_percent: f64,
    pub operating_expenses_irt: f64,
    #[serde(default)]
    pub operating_profit_irt: f64,
    #[serde(default)]
    pub fx_gain_loss_irt: f64,
    #[serde(default)]
    pub profit_before_tax_irt: f64,
    #[serde(default)]
    pub income_tax_expense_irt: f64,
    pub net_profit_irt: f64,
    pub net_margin_percent: f64,
    #[serde(default)]
    pub legal_reserve_estimate_irt: f64,
    #[serde(default)]
    pub eps_irt: Option<f64>,
    pub vat_collected_irt: f64,
    pub vat_paid_irt: f64,
    pub net_vat_payable_irt: f64,
    pub revenue_lines: Vec<StatementLine>,
    pub expense_lines: Vec<StatementLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BalanceSheetReport {
    pub as_of_jalali: String,
    pub cash_and_banks_irt: f64,
    #[serde(default)]
    pub petty_cash_irt: f64,
    pub fx_and_gold_irt: f64,
    pub accounts_receivable_irt: f64,
    pub inventory_value_irt: f64,
    #[serde(default)]
    pub inventory_nrv_reserve_irt: f64,
    #[serde(default)]
    pub fixed_assets_net_irt: f64,
    #[serde(default)]
    pub current_assets_irt: f64,
    #[serde(default)]
    pub non_current_assets_irt: f64,
    pub total_assets_irt: f64,
    pub accounts_payable_irt: f64,
    pub payable_cheques_irt: f64,
    #[serde(default)]
    pub payroll_liabilities_irt: f64,
    #[serde(default)]
    pub contract_liabilities_irt: f64,
    pub vat_payable_irt: f64,
    #[serde(default)]
    pub income_tax_payable_irt: f64,
    #[serde(default)]
    pub severance_reserve_irt: f64,
    #[serde(default)]
    pub current_liabilities_irt: f64,
    #[serde(default)]
    pub non_current_liabilities_irt: f64,
    pub total_liabilities_irt: f64,
    #[serde(default)]
    pub paid_in_capital_irt: f64,
    #[serde(default)]
    pub legal_reserve_irt: f64,
    #[serde(default)]
    pub retained_earnings_irt: f64,
    pub net_equity_irt: f64,
    pub equation_balanced: bool,
    pub asset_lines: Vec<StatementLine>,
    pub liability_lines: Vec<StatementLine>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AccountReconciliation {
    pub id: String,
    pub account_id: String,
    pub account_name: String,
    pub statement_date: String,
    pub jalali_date: String,
    pub statement_balance: f64,
    pub book_balance: f64,
    pub difference: f64,
    pub reconciled_tx_count: i64,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileAccountInput {
    pub account_id: String,
    pub statement_balance: f64,
    pub statement_date: Option<String>,
    #[serde(default)]
    pub tx_ids: Vec<String>,
    #[serde(default)]
    pub post_adjustment: bool,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntegrityCheckItem {
    pub code: String,
    pub title: String,
    pub passed: bool,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LedgerIntegrityReport {
    pub checked_at_jalali: String,
    pub overall_ok: bool,
    pub score: i32,
    pub fiscal_lock_date: Option<String>,
    pub fiscal_lock_jalali: Option<String>,
    pub total_journal_entries: i64,
    pub unbalanced_entries: i64,
    pub reconciled_tx_percent: f64,
    pub checks: Vec<IntegrityCheckItem>,
}

// =========================================================================
// v2.0.0 NERO BUSINESS ERP MODELS (POS, INVENTORY, PARTIES, INVOICES)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Product {
    pub id: String,
    pub sku: String,
    pub barcode: Option<String>,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub buy_price: f64,
    pub avg_cost: f64,
    pub sell_price: f64,
    pub profit_per_unit: f64,
    pub margin_percent: f64,
    pub stock_qty: f64,
    pub min_stock_alert: f64,
    pub is_low_stock: bool,
    pub stock_value_cost: f64,
    pub vat_exempt: bool,
    pub is_service: bool,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateProductInput {
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: String,
    #[serde(default = "default_prod_cat")]
    pub category: String,
    #[serde(default = "default_prod_unit")]
    pub unit: String,
    #[serde(default)]
    pub buy_price: f64,
    pub sell_price: f64,
    #[serde(default)]
    pub stock_qty: f64,
    #[serde(default = "default_min_stock")]
    pub min_stock_alert: f64,
    #[serde(default)]
    pub vat_exempt: bool,
    #[serde(default)]
    pub is_service: bool,
    pub notes: Option<String>,
}

fn default_prod_cat() -> String { "عمومی".to_string() }
fn default_prod_unit() -> String { "عدد".to_string() }
fn default_min_stock() -> f64 { 5.0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateProductInput {
    pub sku: Option<String>,
    pub barcode: Option<String>,
    pub name: Option<String>,
    pub category: Option<String>,
    pub unit: Option<String>,
    pub buy_price: Option<f64>,
    pub sell_price: Option<f64>,
    pub min_stock_alert: Option<f64>,
    pub vat_exempt: Option<bool>,
    pub is_service: Option<bool>,
    pub is_active: Option<bool>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StockMovement {
    pub id: String,
    pub product_id: String,
    pub product_name: String,
    pub kind: String,
    pub qty_delta: f64,
    pub unit_cost: f64,
    pub balance_after: f64,
    pub ref_type: Option<String>,
    pub ref_id: Option<String>,
    pub notes: Option<String>,
    pub occurred_at: String,
    pub jalali_date: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdjustStockInput {
    pub product_id: String,
    pub qty_delta: f64, // positive = stock in, negative = stock out / waste
    pub unit_cost: Option<f64>,
    pub notes: Option<String>,
    pub occurred_at: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Party {
    pub id: String,
    pub kind: String, // customer, supplier, both
    pub name: String,
    pub company: Option<String>,
    pub phone: Option<String>,
    pub national_id: Option<String>,
    pub economic_code: Option<String>,
    pub address: Option<String>,
    pub credit_limit_irt: f64,
    pub balance_irt: f64, // >0 customer owes us, <0 we owe supplier
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePartyInput {
    #[serde(default = "default_customer")]
    pub kind: String,
    pub name: String,
    pub company: Option<String>,
    pub phone: Option<String>,
    pub national_id: Option<String>,
    pub economic_code: Option<String>,
    pub address: Option<String>,
    #[serde(default)]
    pub credit_limit_irt: f64,
    #[serde(default)]
    pub opening_balance_irt: f64,
    pub notes: Option<String>,
}

fn default_customer() -> String { "customer".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdatePartyInput {
    pub kind: Option<String>,
    pub name: Option<String>,
    pub company: Option<String>,
    pub phone: Option<String>,
    pub national_id: Option<String>,
    pub economic_code: Option<String>,
    pub address: Option<String>,
    pub credit_limit_irt: Option<f64>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlePartyInput {
    pub direction: String, // receive (customer pays us) | pay (we pay supplier)
    pub amount_irt: f64,
    pub account_id: String,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessInvoiceItem {
    pub product_id: Option<String>,
    pub sku: Option<String>,
    pub name: String,
    #[serde(default = "default_prod_unit")]
    pub unit: String,
    pub quantity: f64,
    pub unit_price: f64,
    #[serde(default)]
    pub cost_price: f64,
    #[serde(default)]
    pub discount: f64,
    #[serde(default)]
    pub vat_exempt: bool,
    #[serde(default)]
    pub line_total: f64,
    #[serde(default)]
    pub line_cogs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessInvoice {
    pub id: String,
    pub invoice_number: String,
    pub kind: String, // sale, purchase, sale_return, purchase_return
    pub party_id: Option<String>,
    pub party_name: String,
    pub items: Vec<BusinessInvoiceItem>,
    pub subtotal: f64,
    pub discount: f64,
    pub vat_percent: f64,
    pub vat_amount: f64,
    pub total: f64,
    pub paid_amount: f64,
    pub remaining_amount: f64,
    pub cogs_total: f64,
    pub gross_profit: f64,
    pub payment_method: String,
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub status: String,
    pub issue_date: String,
    pub jalali_issue_date: String,
    pub due_date: Option<String>,
    pub jalali_due_date: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateBusinessInvoiceInput {
    #[serde(default = "default_sale")]
    pub kind: String, // sale, purchase, sale_return, purchase_return
    pub party_id: Option<String>,
    pub party_name: Option<String>,
    pub items: Vec<BusinessInvoiceItem>,
    #[serde(default)]
    pub discount: f64,
    pub vat_percent: Option<f64>,
    pub paid_amount: Option<f64>, // None => full payment (POS default)
    #[serde(default = "default_pos_card")]
    pub payment_method: String, // pos_card, cash, transfer, credit
    pub account_id: Option<String>,
    pub issue_date: Option<String>,
    pub due_date: Option<String>,
    pub notes: Option<String>,
}

fn default_sale() -> String { "sale".to_string() }
fn default_pos_card() -> String { "pos_card".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayBusinessInvoiceInput {
    pub account_id: String,
    pub amount: f64,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopProductStat {
    pub product_id: String,
    pub name: String,
    pub qty_sold: f64,
    pub revenue_irt: f64,
    pub profit_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusinessSummary {
    pub jalali_today: String,
    pub month_name: String,
    pub today_sales_irt: f64,
    pub today_profit_irt: f64,
    pub today_invoice_count: i64,
    pub monthly_sales_irt: f64,
    pub monthly_purchases_irt: f64,
    pub monthly_cogs_irt: f64,
    pub monthly_gross_profit_irt: f64,
    pub monthly_gross_margin_percent: f64,
    pub monthly_operating_expenses_irt: f64,
    pub monthly_net_profit_irt: f64,
    pub monthly_vat_collected_irt: f64,
    pub total_inventory_cost_irt: f64,
    pub total_inventory_retail_irt: f64,
    pub total_products_count: i64,
    pub low_stock_count: i64,
    pub total_customer_receivables_irt: f64,
    pub total_supplier_payables_irt: f64,
    pub pending_cheques_payable_irt: f64,
    pub pending_cheques_receivable_irt: f64,
    pub low_stock_products: Vec<Product>,
    pub top_products: Vec<TopProductStat>,
    pub recent_invoices: Vec<BusinessInvoice>,
}

// =========================================================================
// v3.0.0 NERO CORPORATE ERP MODELS (COST CENTERS, PAYROLL, ASSETS, PETTY CASH, CLOSINGS)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostCenter {
    pub id: String,
    pub code: String,
    pub name: String,
    pub manager_name: Option<String>,
    pub monthly_budget_irt: f64,
    pub color: String,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateCostCenterInput {
    pub code: Option<String>,
    pub name: String,
    pub manager_name: Option<String>,
    #[serde(default)]
    pub monthly_budget_irt: f64,
    #[serde(default = "default_cc_color")]
    pub color: String,
    pub notes: Option<String>,
}
fn default_cc_color() -> String {
    "#6366F1".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CostCenterReportRow {
    pub cost_center_id: String,
    pub code: String,
    pub name: String,
    pub manager_name: Option<String>,
    pub color: String,
    pub monthly_budget_irt: f64,
    pub revenue_irt: f64,
    pub expenses_irt: f64,
    pub payroll_cost_irt: f64,
    pub total_cost_irt: f64,
    pub net_contribution_irt: f64,
    pub budget_utilization_percent: f64,
    pub variance_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Employee {
    pub id: String,
    pub employee_code: String,
    pub full_name: String,
    pub national_id: Option<String>,
    pub role_title: String,
    pub department: String,
    pub cost_center_id: Option<String>,
    pub cost_center_name: Option<String>,
    pub base_salary_irt: f64,
    pub housing_allowance_irt: f64,
    pub food_allowance_irt: f64,
    pub children_count: i32,
    pub other_allowance_irt: f64,
    pub insurance_employee_pct: f64,
    pub insurance_employer_pct: f64,
    pub tax_exempt_monthly_irt: f64,
    pub bank_sheba: Option<String>,
    pub hire_date: String,
    pub jalali_hire_date: String,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
    pub est_gross_irt: f64,
    pub est_employee_insurance_irt: f64,
    pub est_employer_insurance_irt: f64,
    pub est_tax_irt: f64,
    pub est_net_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateEmployeeInput {
    pub employee_code: Option<String>,
    pub full_name: String,
    pub national_id: Option<String>,
    pub role_title: String,
    #[serde(default = "default_dept")]
    pub department: String,
    pub cost_center_id: Option<String>,
    pub base_salary_irt: f64,
    #[serde(default)]
    pub housing_allowance_irt: f64,
    #[serde(default)]
    pub food_allowance_irt: f64,
    #[serde(default)]
    pub children_count: i32,
    #[serde(default)]
    pub other_allowance_irt: f64,
    #[serde(default = "default_emp_ins")]
    pub insurance_employee_pct: f64,
    #[serde(default = "default_er_ins")]
    pub insurance_employer_pct: f64,
    #[serde(default = "default_tax_exempt")]
    pub tax_exempt_monthly_irt: f64,
    pub bank_sheba: Option<String>,
    pub hire_date: Option<String>,
    pub notes: Option<String>,
}
fn default_dept() -> String { "عمومی".to_string() }
fn default_emp_ins() -> f64 { 7.0 }
fn default_er_ins() -> f64 { 23.0 }
fn default_tax_exempt() -> f64 { 24_000_000.0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateEmployeeInput {
    pub full_name: Option<String>,
    pub role_title: Option<String>,
    pub department: Option<String>,
    pub cost_center_id: Option<String>,
    pub base_salary_irt: Option<f64>,
    pub housing_allowance_irt: Option<f64>,
    pub food_allowance_irt: Option<f64>,
    pub children_count: Option<i32>,
    pub other_allowance_irt: Option<f64>,
    pub insurance_employee_pct: Option<f64>,
    pub insurance_employer_pct: Option<f64>,
    pub tax_exempt_monthly_irt: Option<f64>,
    pub bank_sheba: Option<String>,
    pub is_active: Option<bool>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollItem {
    pub id: String,
    pub run_id: String,
    pub employee_id: String,
    pub employee_name: String,
    pub employee_code: String,
    pub role_title: String,
    pub department: String,
    pub cost_center_id: Option<String>,
    pub base_salary_irt: f64,
    pub allowances_irt: f64,
    pub overtime_bonus_irt: f64,
    pub gross_salary_irt: f64,
    pub employee_insurance_irt: f64,
    pub employer_insurance_irt: f64,
    pub income_tax_irt: f64,
    pub other_deductions_irt: f64,
    pub net_salary_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollRun {
    pub id: String,
    pub jalali_month: String,
    pub run_date: String,
    pub jalali_run_date: String,
    pub employee_count: i64,
    pub total_gross_irt: f64,
    pub total_employee_insurance_irt: f64,
    pub total_employer_insurance_irt: f64,
    pub total_tax_irt: f64,
    pub total_deductions_irt: f64,
    pub total_net_irt: f64,
    pub total_company_cost_irt: f64,
    pub status: String,
    pub account_id: Option<String>,
    pub journal_entry_id: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub items: Vec<PayrollItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayrollEmployeeAdjustment {
    pub employee_id: String,
    #[serde(default)]
    pub overtime_bonus_irt: f64,
    #[serde(default)]
    pub other_deductions_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunPayrollInput {
    pub jalali_month: Option<String>,
    pub run_date: Option<String>,
    pub account_id: Option<String>,
    #[serde(default)]
    pub pay_immediately: bool,
    #[serde(default)]
    pub adjustments: Vec<PayrollEmployeeAdjustment>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PayPayrollInput {
    pub account_id: String,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FixedAsset {
    pub id: String,
    pub asset_code: String,
    pub name: String,
    pub category: String,
    pub cost_center_id: Option<String>,
    pub cost_center_name: Option<String>,
    pub purchase_date: String,
    pub jalali_purchase_date: String,
    pub purchase_cost_irt: f64,
    pub salvage_value_irt: f64,
    pub useful_life_months: i32,
    pub depreciation_method: String,
    pub monthly_depreciation_irt: f64,
    pub accumulated_depreciation_irt: f64,
    pub book_value_irt: f64,
    pub last_depreciated_month: Option<String>,
    pub status: String,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateFixedAssetInput {
    pub asset_code: Option<String>,
    pub name: String,
    #[serde(default = "default_asset_cat")]
    pub category: String,
    pub cost_center_id: Option<String>,
    pub purchase_date: Option<String>,
    pub purchase_cost_irt: f64,
    #[serde(default)]
    pub salvage_value_irt: f64,
    #[serde(default = "default_asset_life")]
    pub useful_life_months: i32,
    #[serde(default = "default_depr_method")]
    pub depreciation_method: String,
    pub account_id: Option<String>,
    pub notes: Option<String>,
}
fn default_asset_cat() -> String { "تجهیزات اداری و IT".to_string() }
fn default_asset_life() -> i32 { 60 }
fn default_depr_method() -> String { "straight_line".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DepreciationRunResult {
    pub jalali_month: String,
    pub assets_processed: usize,
    pub total_depreciation_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PettyCashFund {
    pub id: String,
    pub name: String,
    pub custodian_name: String,
    pub cost_center_id: Option<String>,
    pub cost_center_name: Option<String>,
    pub imprest_limit_irt: f64,
    pub current_balance_irt: f64,
    pub pending_vouchers_count: i64,
    pub pending_vouchers_irt: f64,
    pub is_active: bool,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePettyCashFundInput {
    pub name: String,
    pub custodian_name: String,
    pub cost_center_id: Option<String>,
    pub imprest_limit_irt: f64,
    #[serde(default)]
    pub initial_balance_irt: f64,
    pub source_account_id: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PettyCashVoucher {
    pub id: String,
    pub fund_id: String,
    pub fund_name: String,
    pub voucher_number: String,
    pub title: String,
    pub amount_irt: f64,
    pub gl_code: String,
    pub cost_center_id: Option<String>,
    pub cost_center_name: Option<String>,
    pub voucher_date: String,
    pub jalali_date: String,
    pub status: String,
    pub receipt_ref: Option<String>,
    pub notes: Option<String>,
    pub journal_entry_id: Option<String>,
    pub reviewed_by: Option<String>,
    pub reviewed_at: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreatePettyCashVoucherInput {
    pub fund_id: String,
    pub title: String,
    pub amount_irt: f64,
    #[serde(default = "default_exp_gl")]
    pub gl_code: String,
    pub cost_center_id: Option<String>,
    pub voucher_date: Option<String>,
    pub receipt_ref: Option<String>,
    pub notes: Option<String>,
    #[serde(default)]
    pub auto_approve: bool,
}
fn default_exp_gl() -> String { "6100".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplenishPettyCashInput {
    pub source_account_id: String,
    pub amount_irt: f64,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shareholder {
    pub id: String,
    pub full_name: String,
    pub national_id: Option<String>,
    pub share_percent: f64,
    pub contributed_capital_irt: f64,
    pub role_title: String,
    pub phone: Option<String>,
    pub notes: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateShareholderInput {
    pub full_name: String,
    pub national_id: Option<String>,
    pub share_percent: f64,
    pub contributed_capital_irt: f64,
    #[serde(default = "default_sh_role")]
    pub role_title: String,
    pub phone: Option<String>,
    pub notes: Option<String>,
}
fn default_sh_role() -> String { "سهامدار".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FiscalClosing {
    pub id: String,
    pub fiscal_year_label: String,
    pub closing_date: String,
    pub jalali_closing_date: String,
    pub total_revenue_irt: f64,
    pub total_cogs_irt: f64,
    pub total_expenses_irt: f64,
    pub net_profit_irt: f64,
    #[serde(default)]
    pub legal_reserve_irt: f64,
    #[serde(default)]
    pub tax_provision_irt: f64,
    pub journal_entry_id: Option<String>,
    pub notes: Option<String>,
    pub closed_by: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CloseFiscalYearInput {
    pub fiscal_year_label: String,
    pub closing_date: Option<String>,
    pub from_date: Option<String>,
    #[serde(default = "default_true_flag")]
    pub lock_period: bool,
    #[serde(default = "default_true_flag")]
    pub allocate_legal_reserve: bool, // Art. 140 Commercial Code: 5% up to 10% of paid-in capital
    pub notes: Option<String>,
}
fn default_true_flag() -> bool { true }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CashFlowStatement {
    pub from_date: String,
    pub to_date: String,
    pub from_jalali: String,
    pub to_jalali: String,
    pub operating_inflow_irt: f64,
    pub operating_outflow_irt: f64,
    pub net_operating_irt: f64,
    pub investing_inflow_irt: f64,
    pub investing_outflow_irt: f64,
    pub net_investing_irt: f64,
    pub financing_inflow_irt: f64,
    pub financing_outflow_irt: f64,
    pub net_financing_irt: f64,
    pub net_cash_change_irt: f64,
    pub ending_cash_and_banks_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarterlyTaxPartyRow {
    pub party_name: String,
    pub national_id: Option<String>,
    pub economic_code: Option<String>,
    pub invoice_count: i64,
    pub taxable_amount_irt: f64,
    pub vat_amount_irt: f64,
    pub total_amount_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuarterlyTaxReport {
    pub from_date: String,
    pub to_date: String,
    pub from_jalali: String,
    pub to_jalali: String,
    pub total_sales_taxable_irt: f64,
    pub total_sales_vat_irt: f64,
    pub total_purchases_taxable_irt: f64,
    pub total_purchases_vat_irt: f64,
    pub net_vat_payable_irt: f64,
    pub payroll_tax_withheld_irt: f64,
    pub social_security_total_irt: f64,
    pub sales_by_party: Vec<QuarterlyTaxPartyRow>,
    pub purchases_by_party: Vec<QuarterlyTaxPartyRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CorporateSummary {
    pub jalali_today: String,
    pub current_jalali_month: String,
    pub month_name: String,
    pub cash_and_banks_irt: f64,
    pub petty_cash_total_irt: f64,
    pub fixed_assets_book_value_irt: f64,
    pub active_employees_count: i64,
    pub monthly_payroll_cost_irt: f64,
    pub monthly_revenue_irt: f64,
    pub monthly_expenses_irt: f64,
    pub monthly_net_profit_irt: f64,
    pub pending_petty_vouchers_count: i64,
    pub pending_petty_vouchers_irt: f64,
    pub total_receivables_irt: f64,
    pub total_payables_irt: f64,
    pub net_vat_payable_irt: f64,
    pub total_shareholders_capital_irt: f64,
    pub cost_centers_count: i64,
    pub cost_center_report: Vec<CostCenterReportRow>,
    pub recent_payroll_runs: Vec<PayrollRun>,
    pub recent_closings: Vec<FiscalClosing>,
}

// =========================================================================
// v3.1.0 IRANIAN NATIONAL ACCOUNTING STANDARDS (1-43 — سازمان حسابرسی)
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IranianStandardItem {
    pub number: u32,
    pub title_fa: String,
    pub revision_fa: String,
    pub category: String, // presentation, revenue_inventory, assets_fx, payroll_tax_equity, specialized
    pub status: String,   // compliant, action_recommended, superseded_by_43, specialized_manual_gl
    pub applies_to_edition: bool,
    pub gl_codes: Vec<String>,
    pub detail_fa: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StandardsQuickActions {
    pub fx_accounts_count: usize,
    pub estimated_fx_revaluation_diff_irt: f64,
    pub estimated_severance_total_irt: f64,
    pub recorded_severance_reserve_irt: f64,
    pub estimated_severance_gap_irt: f64,
    pub estimated_tax_base_irt: f64,
    pub estimated_tax_provision_25pct_irt: f64,
    pub recorded_tax_provision_irt: f64,
    pub lcnrv_affected_products_count: usize,
    pub estimated_lcnrv_writedown_irt: f64,
    pub active_contracts_count: usize,
    pub pending_contract_liability_irt: f64,
    pub current_legal_reserve_irt: f64,
    pub legal_reserve_cap_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IranianStandardsReport {
    pub edition: String,
    pub checked_at_jalali: String,
    pub total_official_standards: usize,
    pub applicable_count: usize,
    pub compliant_count: usize,
    pub action_recommended_count: usize,
    pub superseded_count: usize,
    pub specialized_count: usize,
    pub compliance_percent: f64,
    pub effective_note_fa: String,
    pub quick_actions: StandardsQuickActions,
    pub standards: Vec<IranianStandardItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FxRevaluationResult {
    pub entry_date: String,
    pub jalali_date: String,
    pub accounts_revalued: usize,
    pub total_gain_irt: f64,
    pub total_loss_irt: f64,
    pub net_effect_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeveranceAccrualResult {
    pub as_of_date: String,
    pub jalali_date: String,
    pub employees_count: usize,
    pub target_reserve_irt: f64,
    pub previous_reserve_irt: f64,
    pub adjustment_posted_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxProvisionResult {
    pub as_of_date: String,
    pub jalali_date: String,
    pub taxable_profit_irt: f64,
    pub tax_rate_percent: f64,
    pub target_provision_irt: f64,
    pub previous_provision_irt: f64,
    pub adjustment_posted_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryLcnrvItem {
    pub product_id: String,
    pub sku: String,
    pub name: String,
    pub stock_qty: f64,
    pub avg_cost: f64,
    pub nrv_price: f64,
    pub writedown_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InventoryLcnrvResult {
    pub as_of_date: String,
    pub jalali_date: String,
    pub affected_items: Vec<InventoryLcnrvItem>,
    pub target_reserve_irt: f64,
    pub previous_reserve_irt: f64,
    pub adjustment_posted_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractObligation {
    pub id: String,
    pub contract_id: String,
    pub title: String,
    pub allocated_price_irt: f64,
    pub satisfaction_method: String,
    pub progress_percent: f64,
    pub recognized_irt: f64,
    pub status: String,
    pub satisfied_date: Option<String>,
    pub jalali_satisfied_date: Option<String>,
    pub journal_entry_id: Option<String>,
    pub sort_order: i32,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevenueContract {
    pub id: String,
    pub contract_number: String,
    pub party_id: Option<String>,
    pub customer_name: String,
    pub title: String,
    pub total_price_irt: f64,
    pub advance_received_irt: f64,
    pub recognized_revenue_irt: f64,
    pub deferred_liability_irt: f64, // Standard 43 Contract Liability (GL 2160)
    pub start_date: String,
    pub jalali_start_date: String,
    pub end_date: Option<String>,
    pub status: String,
    pub notes: Option<String>,
    pub obligations: Vec<ContractObligation>,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateContractObligationInput {
    pub title: String,
    pub allocated_price_irt: f64,
    #[serde(default = "default_point_in_time")]
    pub satisfaction_method: String,
}
fn default_point_in_time() -> String { "point_in_time".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateRevenueContractInput {
    pub contract_number: Option<String>,
    pub party_id: Option<String>,
    pub customer_name: String,
    pub title: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    #[serde(default)]
    pub initial_advance_irt: f64,
    pub account_id: Option<String>,
    pub obligations: Vec<CreateContractObligationInput>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReceiveContractAdvanceInput {
    pub amount_irt: f64,
    pub account_id: String,
    pub occurred_at: Option<String>,
    pub notes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SatisfyObligationInput {
    #[serde(default = "default_100_pct")]
    pub progress_percent: f64,
    pub satisfied_date: Option<String>,
    pub cost_center_id: Option<String>,
    pub notes: Option<String>,
}
fn default_100_pct() -> f64 { 100.0 }

// Standard 44 (IFRS 16 — Leases, effective 1405): Right-of-Use Asset (1550) & Lease Liability (2320)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecognizeLeaseInput {
    pub title: String,
    pub monthly_rent_irt: f64,
    pub term_months: i32,
    #[serde(default = "default_discount_rate")]
    pub annual_discount_rate_pct: f64,
    pub start_date: Option<String>,
    pub cost_center_id: Option<String>,
}
fn default_discount_rate() -> f64 { 24.0 }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaseRecognitionResult {
    pub title: String,
    pub start_date: String,
    pub jalali_start_date: String,
    pub monthly_rent_irt: f64,
    pub term_months: i32,
    pub annual_discount_rate_pct: f64,
    pub present_value_irt: f64,
    pub monthly_rou_depreciation_irt: f64,
    pub journal_entry_id: String,
}

// =========================================================================
// v4.0.0 COMPLETE ACCOUNTING WORKBENCHES
// =========================================================================

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BankStatementRowInput {
    pub date: String,
    pub amount_irt: f64,
    #[serde(default = "default_debit_dir")]
    pub direction: String, // "credit" (deposit/inflow) | "debit" (withdrawal/outflow)
    pub reference: Option<String>,
    #[serde(default)]
    pub description: String,
}
fn default_debit_dir() -> String { "debit".to_string() }

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoReconcileInput {
    pub account_id: String,
    pub statement_ending_balance_irt: Option<f64>,
    pub fee_tolerance_irt: Option<f64>,
    pub date_window_days: Option<i32>,
    pub auto_mark_matched: Option<bool>,
    pub csv_text: Option<String>,
    pub rows: Option<Vec<BankStatementRowInput>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReconcileMatchedPair {
    pub statement_index: usize,
    pub statement_date: String,
    pub statement_amount_irt: f64,
    pub transaction_ids: Vec<String>,
    pub ledger_amount_irt: f64,
    pub diff_irt: f64,
    pub match_type: String, // "exact" | "fee_tolerance" | "shaparak_split_1_to_n"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoReconcileResult {
    pub account_id: String,
    pub account_name: String,
    pub total_statement_rows: usize,
    pub matched_count: usize,
    pub marked_reconciled_count: usize,
    pub matched_pairs: Vec<ReconcileMatchedPair>,
    pub unmatched_bank_items: Vec<BankStatementRowInput>,
    pub unmatched_ledger_tx_ids: Vec<String>,
    pub deposits_in_transit_irt: f64,
    pub outstanding_payments_irt: f64,
    pub unrecorded_bank_credits_irt: f64,
    pub unrecorded_bank_debits_irt: f64,
    pub book_balance_irt: f64,
    pub adjusted_book_balance_irt: f64,
    pub statement_balance_irt: Option<f64>,
    pub adjusted_bank_balance_irt: Option<f64>,
    pub proof_difference_irt: f64,
    pub proof_balanced: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RasGiriItemInput {
    pub label: Option<String>,
    pub amount_irt: f64,
    pub due_date: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RasGiriInput {
    pub cheque_ids: Option<Vec<String>>,
    pub items: Option<Vec<RasGiriItemInput>>,
    pub base_date: Option<String>,
    pub monthly_discount_rate_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RasGiriItemBreakdown {
    pub label: String,
    pub amount_irt: f64,
    pub due_jalali: String,
    pub days_from_base: i64,
    pub weight_pct: f64,
    pub present_value_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RasGiriResult {
    pub base_jalali: String,
    pub count: usize,
    pub total_amount_irt: f64,
    pub weighted_average_days: f64,
    pub ras_jalali_date: String,
    pub ras_iso_date: String,
    pub monthly_discount_rate_pct: f64,
    pub total_present_value_irt: f64,
    pub total_discount_cost_irt: f64,
    pub items: Vec<RasGiriItemBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxBracketDetail {
    pub label: String,
    pub rate_pct: f64,
    pub bracket_amount_irt: f64,
    pub tax_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FreelanceArt131TaxReport {
    pub jalali_year: i32,
    pub gross_income_irt: f64,
    pub deductible_expenses_irt: f64,
    pub net_taxable_profit_irt: f64,
    pub art101_exemption_irt: f64,
    pub taxable_base_irt: f64,
    pub estimated_annual_tax_irt: f64,
    pub effective_rate_pct: f64,
    pub recommended_monthly_reserve_irt: f64,
    pub brackets: Vec<TaxBracketDetail>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct VatReturnInput {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub exempt_sales_irt: Option<f64>,
    pub prior_credit_irt: Option<f64>,
    pub post_closing_voucher: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VatReturnReport {
    pub from_jalali: String,
    pub to_jalali: String,
    pub taxable_sales_irt: f64,
    pub exempt_sales_irt: f64,
    pub output_vat_irt: f64,
    pub total_input_vat_irt: f64,
    pub deductible_ratio_pct: f64,
    pub deductible_input_vat_irt: f64,
    pub non_deductible_input_vat_irt: f64,
    pub prior_credit_irt: f64,
    pub net_vat_payable_irt: f64,
    pub carry_forward_credit_irt: f64,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaseScheduleInput {
    pub asset_title: String,
    pub monthly_payment_irt: f64,
    pub term_months: u32,
    #[serde(default = "default_discount_rate")]
    pub annual_discount_rate_pct: f64,
    pub start_date: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaseScheduleRow {
    pub month: u32,
    pub opening_liability_irt: f64,
    pub interest_irt: f64,
    pub payment_irt: f64,
    pub principal_irt: f64,
    pub closing_liability_irt: f64,
    pub rou_amortization_irt: f64,
    pub closing_rou_nbv_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LeaseScheduleReport {
    pub asset_title: String,
    pub initial_rou_and_liability_irt: f64,
    pub total_payments_irt: f64,
    pub total_interest_irt: f64,
    pub monthly_rou_amortization_irt: f64,
    pub rows: Vec<LeaseScheduleRow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetImpairmentInput {
    pub asset_id: String,
    pub fair_value_less_disposal_irt: f64,
    pub value_in_use_irt: f64,
    pub post_voucher: Option<bool>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AssetImpairmentResult {
    pub asset_id: String,
    pub asset_name: String,
    pub carrying_amount_irt: f64,
    pub recoverable_amount_irt: f64,
    pub impairment_loss_irt: f64,
    pub impaired: bool,
    pub journal_entry_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PortfolioAssetSlice {
    pub asset_class: String,
    pub label: String,
    pub amount_irt: f64,
    pub share_pct: f64,
    pub account_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PersonalPortfolioReport {
    pub total_assets_irt: f64,
    pub liquid_irt: f64,
    pub hedge_fx_gold_irt: f64,
    pub savings_irt: f64,
    pub slices: Vec<PortfolioAssetSlice>,
    pub due_recurring_count: usize,
    pub due_recurring_total_irt: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AutoRule {
    pub id: String,
    pub pattern: String,
    pub match_kind: String,
    pub target_kind: Option<String>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub account_id: Option<String>,
    pub account_name: Option<String>,
    pub clean_title: Option<String>,
    pub hit_count: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpsertAutoRuleInput {
    pub pattern: String,
    #[serde(default = "default_contains_rule")]
    pub match_kind: String,
    pub target_kind: Option<String>,
    pub category_id: Option<String>,
    pub account_id: Option<String>,
    pub clean_title: Option<String>,
}
fn default_contains_rule() -> String {
    "contains".into()
}
