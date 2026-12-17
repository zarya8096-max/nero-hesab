export type AgentPolicy = 'read_only' | 'propose_only' | 'auto_under_limit' | 'full_access';

export interface Account {
  id: string;
  name: string;
  account_type: 'bank_card' | 'cash' | 'crypto' | 'fx' | 'savings';
  currency: string;
  balance: number;
  balance_irt: number;
  bank_name?: string | null;
  card_number?: string | null;
  sheba?: string | null;
  color: string;
  icon: string;
  is_default: boolean;
  is_archived: boolean;
  created_at: string;
}

export interface Category {
  id: string;
  name: string;
  kind: 'income' | 'expense';
  icon: string;
  color: string;
  is_system: boolean;
  sort_order: number;
}

export interface Transaction {
  id: string;
  kind: 'income' | 'expense' | 'transfer';
  amount: number;
  currency: string;
  amount_irt: number;
  account_id: string;
  account_name?: string | null;
  to_account_id?: string | null;
  to_account_name?: string | null;
  to_amount?: number | null;
  exchange_rate: number;
  category_id?: string | null;
  category_name?: string | null;
  category_icon?: string | null;
  category_color?: string | null;
  project_id?: string | null;
  project_title?: string | null;
  client_id?: string | null;
  client_name?: string | null;
  invoice_id?: string | null;
  debt_id?: string | null;
  title: string;
  notes?: string | null;
  tags: string[];
  occurred_at: string;
  jalali_date: string;
  source: string;
  actor_name: string;
  idempotency_key?: string | null;
  is_reconciled?: boolean;
  created_at: string;
}

export interface Client {
  id: string;
  name: string;
  company?: string | null;
  email?: string | null;
  phone?: string | null;
  telegram?: string | null;
  notes?: string | null;
  projects_count: number;
  total_billed_irt: number;
  total_paid_irt: number;
  outstanding_irt: number;
  created_at: string;
}

export interface Project {
  id: string;
  client_id: string;
  client_name: string;
  title: string;
  description?: string | null;
  pricing_type: 'fixed' | 'hourly';
  contract_amount: number;
  currency: string;
  contract_amount_irt: number;
  hourly_rate?: number | null;
  logged_hours: number;
  status: 'lead' | 'active' | 'review' | 'completed' | 'paused';
  progress: number;
  start_date: string;
  due_date?: string | null;
  jalali_start_date: string;
  jalali_due_date?: string | null;
  received_amount: number;
  remaining_amount: number;
  tags: string[];
  created_at: string;
}

export interface InvoiceItem {
  description: string;
  quantity: number;
  unit_price: number;
  total: number;
}

export interface Invoice {
  id: string;
  invoice_number: string;
  client_id: string;
  client_name: string;
  project_id?: string | null;
  project_title?: string | null;
  title: string;
  currency: string;
  items: InvoiceItem[];
  subtotal: number;
  discount: number;
  tax_percent: number;
  tax_amount: number;
  total: number;
  paid_amount: number;
  remaining_amount: number;
  status: 'draft' | 'sent' | 'partial' | 'paid' | 'overdue';
  issue_date: string;
  due_date: string;
  jalali_issue_date: string;
  jalali_due_date: string;
  notes?: string | null;
  payment_info?: string | null;
  created_at: string;
}

export interface Budget {
  id: string;
  category_id: string;
  category_name: string;
  category_icon: string;
  category_color: string;
  jalali_month: string;
  limit_amount: number;
  currency: string;
  spent_amount: number;
  remaining_amount: number;
  percent_used: number;
  status: 'ok' | 'warning' | 'exceeded';
}

export interface SavingsGoal {
  id: string;
  title: string;
  target_amount: number;
  current_amount: number;
  currency: string;
  target_date?: string | null;
  jalali_target_date?: string | null;
  color: string;
  icon: string;
  notes?: string | null;
  percent_complete: number;
  created_at: string;
}

export interface Debt {
  id: string;
  kind: 'receivable' | 'payable';
  person_name: string;
  title: string;
  total_amount: number;
  paid_amount: number;
  remaining_amount: number;
  currency: string;
  due_date?: string | null;
  jalali_due_date?: string | null;
  status: 'open' | 'partial' | 'settled';
  notes?: string | null;
  created_at: string;
}

export interface RecurringBill {
  id: string;
  title: string;
  kind: 'expense' | 'income';
  amount: number;
  currency: string;
  account_id?: string | null;
  account_name?: string | null;
  category_id?: string | null;
  category_name?: string | null;
  frequency: 'monthly' | 'yearly' | 'weekly';
  day_of_month: number;
  next_due_date: string;
  jalali_next_due_date: string;
  is_active: boolean;
  notes?: string | null;
  created_at: string;
}

export interface ExchangeRate {
  currency: string;
  rate_to_irt: number;
  updated_at: string;
  source: string;
}

export interface MonthlyPoint {
  jalali_month: string;
  month_name: string;
  income_irt: number;
  expense_irt: number;
  net_irt: number;
}

export interface CategoryBreakdownItem {
  category_id: string;
  category_name: string;
  category_icon: string;
  category_color: string;
  total_irt: number;
  percent: number;
  tx_count: number;
}

export interface FinancialOverview {
  current_jalali_date: string;
  current_jalali_month: string;
  current_month_name: string;
  total_net_worth_irt: number;
  total_net_worth_usd: number;
  usd_rate_irt: number;
  liquid_irt: number;
  fx_crypto_irt: number;
  monthly_income_irt: number;
  monthly_expense_irt: number;
  monthly_net_irt: number;
  savings_rate_percent: number;
  active_projects_count: number;
  freelance_outstanding_irt: number;
  overdue_invoices_count: number;
  total_receivables_irt: number;
  total_payables_irt: number;
  pending_proposals_count: number;
  runway_months: number;
  monthly_trend: MonthlyPoint[];
  expense_breakdown: CategoryBreakdownItem[];
}

export interface ParsedPersianTx {
  raw_text: string;
  kind: 'income' | 'expense' | 'transfer';
  amount?: number | null;
  currency: string;
  title: string;
  account_hint?: string | null;
  to_account_hint?: string | null;
  matched_account_id?: string | null;
  matched_to_account_id?: string | null;
  matched_category_id?: string | null;
  matched_category_name?: string | null;
  confidence: number;
}

export interface AgentKey {
  id: string;
  name: string;
  key_prefix: string;
  raw_key?: string;
  policy: AgentPolicy;
  auto_limit_irt: number;
  is_active: boolean;
  last_used_at?: string | null;
  request_count: number;
  created_at: string;
}

export interface AgentProposal {
  id: string;
  agent_key_id?: string | null;
  agent_name: string;
  source: string;
  action_type: string;
  summary_fa: string;
  reason?: string | null;
  payload: Record<string, unknown>;
  estimated_amount_irt: number;
  status: 'pending' | 'approved' | 'rejected';
  executed_result?: unknown;
  reviewed_at?: string | null;
  created_at: string;
}

export interface WebhookConfig {
  id: string;
  name: string;
  url: string;
  events: string[];
  secret?: string | null;
  is_active: boolean;
  last_status?: string | null;
  created_at: string;
}

export interface AuditLogEntry {
  id: string;
  actor_type: string;
  actor_name: string;
  action: string;
  entity_type: string;
  entity_id?: string | null;
  summary: string;
  details?: unknown;
  created_at: string;
}

export interface AiProviderConfig {
  id: string;
  name: string;
  provider_type: 'ollama' | 'lm_studio' | 'openrouter' | 'openai_compat' | 'anthropic' | 'gemini';
  base_url: string;
  api_key?: string | null;
  model: string;
  is_default: boolean;
  temperature: number;
  max_tokens: number;
  created_at: string;
}

export interface ToolTraceItem {
  tool_name: string;
  arguments: Record<string, unknown>;
  result_preview: unknown;
  success: boolean;
}

export interface ChatMessage {
  id: string;
  role: 'user' | 'assistant';
  content: string;
  model?: string;
  provider_name?: string;
  used_fallback?: boolean;
  tool_traces?: ToolTraceItem[];
  timestamp: string;
}

export interface AppSettings {
  theme: 'dark' | 'light' | 'system';
  currency_display: 'IRT' | 'IRR';
  persian_digits: boolean;
  workspace_mode: 'personal' | 'freelance' | 'business';
  show_developer_hub: boolean;
  onboarding_completed: boolean;
  monthly_spending_goal_irt: number;
  freelancer_name: string;
  freelancer_title: string;
  freelancer_phone: string;
  freelancer_email: string;
  default_payment_info: string;
  default_agent_policy: AgentPolicy;
  default_agent_auto_limit_irt: number;
  api_port: number;
  fiscal_lock_date?: string | null;
  default_vat_percent?: number;
  business_name?: string;
  business_national_id?: string;
  business_economic_code?: string;
  business_address?: string;
}

export interface DailyCalendarPoint {
  day: number;
  jalali_date: string;
  iso_date: string;
  income_irt: number;
  expense_irt: number;
  tx_count: number;
  intensity: number; // 0..4 heatmap level
}

export interface PersonalSummary {
  jalali_year: number;
  jalali_month: number;
  month_name: string;
  days_in_month: number;
  current_day: number;
  days_remaining: number;
  today_spent_irt: number;
  today_income_irt: number;
  monthly_budget_cap_irt: number;
  monthly_spent_irt: number;
  upcoming_bills_irt: number;
  upcoming_cheques_irt?: number;
  safe_to_spend_total_irt: number;
  safe_to_spend_today_irt: number;
  safe_to_spend_status: 'comfortable' | 'caution' | 'tight';
  daily_calendar: DailyCalendarPoint[];
  upcoming_bills: RecurringBill[];
  goals: SavingsGoal[];
}

export interface ToolSpec {
  name: string;
  description: string;
  is_write: boolean;
  input_schema: Record<string, unknown>;
}

export interface SmartAlert {
  id: string;
  severity: 'info' | 'success' | 'warning' | 'critical';
  category: string;
  title: string;
  message: string;
  action_page?: PageId | null;
}

export interface FinancialInsights {
  health_score: number;
  health_grade: string;
  breakdown: {
    savings_score: number;
    runway_score: number;
    budget_score: number;
    freelance_score: number;
  };
  avg_monthly_income_irt: number;
  avg_monthly_expense_irt: number;
  projected_month_end_net_irt: number;
  alerts: SmartAlert[];
}

export interface ForecastPoint {
  month_index: number;
  jalali_month: string;
  month_name: string;
  projected_income_irt: number;
  projected_expense_irt: number;
  projected_net_irt: number;
  projected_net_worth_irt: number;
}

export interface CashflowForecast {
  base_net_worth_irt: number;
  base_monthly_income_irt: number;
  base_monthly_expense_irt: number;
  ending_net_worth_irt: number;
  total_projected_savings_irt: number;
  points: ForecastPoint[];
}

export interface ParsedSmsItem {
  raw_block: string;
  kind: 'income' | 'expense';
  amount_irt: number;
  original_unit: 'IRR' | 'IRT';
  bank_detected?: string | null;
  matched_account_id?: string | null;
  matched_account_name?: string | null;
  matched_category_id?: string | null;
  matched_category_name?: string | null;
  title: string;
  occurred_at: string;
  jalali_date: string;
  confidence: number;
}

export interface ReceiptOcrResult {
  ok: boolean;
  kind: 'income' | 'expense';
  amount?: number | null;
  currency: string;
  title: string;
  merchant?: string | null;
  jalali_date?: string | null;
  matched_account_id?: string | null;
  matched_category_id?: string | null;
  notes?: string | null;
  model_used: string;
  message: string;
}

export interface AiThread {
  id: string;
  title: string;
  provider_id?: string | null;
  message_count: number;
  created_at: string;
  updated_at: string;
}

export interface StoredAiMessage {
  id: string;
  thread_id: string;
  role: 'user' | 'assistant';
  content: string;
  model?: string | null;
  provider_name?: string | null;
  used_fallback: boolean;
  tool_traces: ToolTraceItem[];
  created_at: string;
}

export interface FreelanceAnalytics {
  total_projects: number;
  active_projects: number;
  completed_projects: number;
  total_contract_value_irt: number;
  total_collected_irt: number;
  total_outstanding_irt: number;
  collection_rate_percent: number;
  total_logged_hours: number;
  effective_hourly_rate_irt: number;
  top_clients: Client[];
}

export interface DomainEvent {
  event_type: string;
  summary_fa: string;
  actor: string;
  payload: unknown;
  timestamp: string;
}

export interface ImportBatch {
  id: string;
  name: string;
  source_type: string;
  status: string;
  total_items: number;
  staged_items: number;
  committed_items: number;
  duplicate_items: number;
  selected_income_irt: number;
  selected_expense_irt: number;
  created_at: string;
  updated_at: string;
}

export interface ImportItem {
  id: string;
  batch_id: string;
  kind: 'income' | 'expense' | 'transfer';
  amount: number;
  currency: string;
  original_unit: string;
  account_id?: string | null;
  to_account_id?: string | null;
  category_id?: string | null;
  project_id?: string | null;
  title: string;
  notes?: string | null;
  occurred_at: string;
  jalali_date: string;
  source_file?: string | null;
  source_preview?: string | null;
  raw_excerpt?: string | null;
  confidence: number;
  is_duplicate: boolean;
  duplicate_reason?: string | null;
  is_selected: boolean;
  status: 'staged' | 'committed' | 'skipped';
  committed_tx_id?: string | null;
  created_at: string;
}

export type PageId =
  | 'dashboard'
  | 'pos'
  | 'inventory'
  | 'parties'
  | 'accounting'
  | 'transactions'
  | 'import'
  | 'accounts'
  | 'freelance'
  | 'budgets'
  | 'debts'
  | 'reports'
  | 'copilot'
  | 'agents'
  | 'settings';

export interface EditionInfo {
  edition: 'personal' | 'freelance' | 'business';
  slug: string;
  app_name_fa: string;
  app_name_en: string;
  tagline_fa: string;
  default_port: number;
  mcp_server_name: string;
  mcp_binary_name: string;
  data_dir_name: string;
  local_only: boolean;
}

export interface Cheque {
  id: string;
  kind: 'payable' | 'receivable';
  sayad_id?: string | null;
  bank_name: string;
  party_name: string;
  amount: number;
  currency: string;
  due_date: string;
  jalali_due_date: string;
  days_until_due: number;
  status: 'pending' | 'cleared' | 'bounced' | 'canceled';
  account_id?: string | null;
  account_name?: string | null;
  notes?: string | null;
  cleared_tx_id?: string | null;
  created_at: string;
}

export interface MonthCategoryComparison {
  category_id: string;
  category_name: string;
  category_color: string;
  current_month_irt: number;
  previous_month_irt: number;
  delta_irt: number;
  delta_percent: number;
}

export interface ProjectMilestone {
  id: string;
  project_id: string;
  project_title: string;
  title: string;
  amount: number;
  currency: string;
  due_date?: string | null;
  jalali_due_date?: string | null;
  status: 'pending' | 'in_progress' | 'delivered' | 'paid';
  sort_order: number;
  invoice_id?: string | null;
  tx_id?: string | null;
  notes?: string | null;
  created_at: string;
}

export interface ProjectProfitability {
  project_id: string;
  project_title: string;
  client_name: string;
  status: string;
  contract_irt: number;
  received_irt: number;
  direct_expenses_irt: number;
  net_profit_irt: number;
  profit_margin_percent: number;
  logged_hours: number;
  effective_hourly_irt: number;
}

// --- v2.0.0 Pro Double-Entry Accounting Types ---

export interface GlAccount {
  code: string;
  name: string;
  account_class: string;
  normal_side: 'debit' | 'credit';
  is_system: boolean;
}

export interface JournalLine {
  id: string;
  entry_id: string;
  gl_code: string;
  gl_name: string;
  account_id?: string | null;
  party_id?: string | null;
  description: string;
  debit_irt: number;
  credit_irt: number;
}

export interface JournalEntry {
  id: string;
  entry_number: number;
  entry_date: string;
  jalali_date: string;
  description: string;
  source_type: string;
  source_id?: string | null;
  total_debit_irt: number;
  total_credit_irt: number;
  is_balanced: boolean;
  actor_name: string;
  created_at: string;
  lines: JournalLine[];
}

export interface TrialBalanceRow {
  gl_code: string;
  gl_name: string;
  account_class: string;
  normal_side: string;
  total_debit_irt: number;
  total_credit_irt: number;
  ending_debit_irt: number;
  ending_credit_irt: number;
}

export interface TrialBalanceReport {
  as_of_jalali: string;
  entry_count: number;
  total_debit_irt: number;
  total_credit_irt: number;
  difference_irt: number;
  is_balanced: boolean;
  rows: TrialBalanceRow[];
}

export interface StatementLine {
  label: string;
  code: string;
  amount_irt: number;
}

export interface IncomeStatementReport {
  from_date: string;
  to_date: string;
  from_jalali: string;
  to_jalali: string;
  gross_revenue_irt: number;
  sales_discounts_irt: number;
  net_revenue_irt: number;
  cogs_irt: number;
  gross_profit_irt: number;
  gross_margin_percent: number;
  operating_expenses_irt: number;
  net_profit_irt: number;
  net_margin_percent: number;
  vat_collected_irt: number;
  vat_paid_irt: number;
  net_vat_payable_irt: number;
  revenue_lines: StatementLine[];
  expense_lines: StatementLine[];
}

export interface BalanceSheetReport {
  as_of_jalali: string;
  cash_and_banks_irt: number;
  fx_and_gold_irt: number;
  accounts_receivable_irt: number;
  inventory_value_irt: number;
  total_assets_irt: number;
  accounts_payable_irt: number;
  payable_cheques_irt: number;
  vat_payable_irt: number;
  total_liabilities_irt: number;
  net_equity_irt: number;
  equation_balanced: boolean;
  asset_lines: StatementLine[];
  liability_lines: StatementLine[];
}

export interface AccountReconciliation {
  id: string;
  account_id: string;
  account_name: string;
  statement_date: string;
  jalali_date: string;
  statement_balance: number;
  book_balance: number;
  difference: number;
  reconciled_tx_count: number;
  notes?: string | null;
  created_at: string;
}

export interface IntegrityCheckItem {
  code: string;
  title: string;
  passed: boolean;
  detail: string;
}

export interface LedgerIntegrityReport {
  checked_at_jalali: string;
  overall_ok: boolean;
  score: number;
  fiscal_lock_date?: string | null;
  fiscal_lock_jalali?: string | null;
  total_journal_entries: number;
  unbalanced_entries: number;
  reconciled_tx_percent: number;
  checks: IntegrityCheckItem[];
}

// --- v2.0.0 Nero Business ERP Types ---

export interface Product {
  id: string;
  sku: string;
  barcode?: string | null;
  name: string;
  category: string;
  unit: string;
  buy_price: number;
  avg_cost: number;
  sell_price: number;
  profit_per_unit: number;
  margin_percent: number;
  stock_qty: number;
  min_stock_alert: number;
  is_low_stock: boolean;
  stock_value_cost: number;
  vat_exempt: boolean;
  is_service: boolean;
  is_active: boolean;
  notes?: string | null;
  created_at: string;
  updated_at: string;
}

export interface StockMovement {
  id: string;
  product_id: string;
  product_name: string;
  kind: string;
  qty_delta: number;
  unit_cost: number;
  balance_after: number;
  ref_type?: string | null;
  ref_id?: string | null;
  notes?: string | null;
  occurred_at: string;
  jalali_date: string;
  created_at: string;
}

export interface Party {
  id: string;
  kind: 'customer' | 'supplier' | 'both';
  name: string;
  company?: string | null;
  phone?: string | null;
  national_id?: string | null;
  economic_code?: string | null;
  address?: string | null;
  credit_limit_irt: number;
  balance_irt: number;
  notes?: string | null;
  created_at: string;
}

export interface BusinessInvoiceItem {
  product_id?: string | null;
  sku?: string | null;
  name: string;
  unit: string;
  quantity: number;
  unit_price: number;
  cost_price?: number;
  discount?: number;
  vat_exempt?: boolean;
  line_total?: number;
  line_cogs?: number;
}

export interface BusinessInvoice {
  id: string;
  invoice_number: string;
  kind: 'sale' | 'purchase' | 'sale_return' | 'purchase_return';
  party_id?: string | null;
  party_name: string;
  items: BusinessInvoiceItem[];
  subtotal: number;
  discount: number;
  vat_percent: number;
  vat_amount: number;
  total: number;
  paid_amount: number;
  remaining_amount: number;
  cogs_total: number;
  gross_profit: number;
  payment_method: string;
  account_id?: string | null;
  account_name?: string | null;
  status: 'paid' | 'partial' | 'unpaid' | 'returned';
  issue_date: string;
  jalali_issue_date: string;
  due_date?: string | null;
  jalali_due_date?: string | null;
  notes?: string | null;
  created_at: string;
}

export interface TopProductStat {
  product_id: string;
  name: string;
  qty_sold: number;
  revenue_irt: number;
  profit_irt: number;
}

export interface BusinessSummary {
  jalali_today: string;
  month_name: string;
  today_sales_irt: number;
  today_profit_irt: number;
  today_invoice_count: number;
  monthly_sales_irt: number;
  monthly_purchases_irt: number;
  monthly_cogs_irt: number;
  monthly_gross_profit_irt: number;
  monthly_gross_margin_percent: number;
  monthly_operating_expenses_irt: number;
  monthly_net_profit_irt: number;
  monthly_vat_collected_irt: number;
  total_inventory_cost_irt: number;
  total_inventory_retail_irt: number;
  total_products_count: number;
  low_stock_count: number;
  total_customer_receivables_irt: number;
  total_supplier_payables_irt: number;
  pending_cheques_payable_irt: number;
  pending_cheques_receivable_irt: number;
  low_stock_products: Product[];
  top_products: TopProductStat[];
  recent_invoices: BusinessInvoice[];
}
