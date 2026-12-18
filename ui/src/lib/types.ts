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
  cost_center_id?: string | null;
  cost_center_name?: string | null;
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
  workspace_mode: 'personal' | 'freelance' | 'business' | 'corporate';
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
  p10_net_worth_irt?: number;
  p90_net_worth_irt?: number;
  scheduled_cheques_net_irt?: number;
  recurring_bills_irt?: number;
}

export interface CashflowForecast {
  base_net_worth_irt: number;
  base_monthly_income_irt: number;
  base_monthly_expense_irt: number;
  ending_net_worth_irt: number;
  total_projected_savings_irt: number;
  income_trend_slope_irt?: number;
  expense_trend_slope_irt?: number;
  monthly_volatility_irt?: number;
  p10_ending_net_worth_irt?: number;
  p90_ending_net_worth_irt?: number;
  crunch_month_jalali?: string | null;
  model_label_fa?: string;
  points: ForecastPoint[];
}

export interface ParsedSmsItem {
  raw_block: string;
  kind: 'income' | 'expense' | 'transfer';
  amount_irt: number;
  original_unit: 'IRR' | 'IRT';
  bank_detected?: string | null;
  matched_account_id?: string | null;
  matched_account_name?: string | null;
  matched_to_account_id?: string | null;
  matched_to_account_name?: string | null;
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
  | 'payroll'
  | 'assets_petty'
  | 'governance'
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
  edition: 'personal' | 'freelance' | 'business' | 'corporate';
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
  operating_profit_irt?: number;
  fx_gain_loss_irt?: number;
  profit_before_tax_irt?: number;
  income_tax_expense_irt?: number;
  net_profit_irt: number;
  net_margin_percent: number;
  legal_reserve_estimate_irt?: number;
  eps_irt?: number | null;
  vat_collected_irt: number;
  vat_paid_irt: number;
  net_vat_payable_irt: number;
  revenue_lines: StatementLine[];
  expense_lines: StatementLine[];
}

export interface BalanceSheetReport {
  as_of_jalali: string;
  cash_and_banks_irt: number;
  petty_cash_irt?: number;
  fx_and_gold_irt: number;
  accounts_receivable_irt: number;
  inventory_value_irt: number;
  inventory_nrv_reserve_irt?: number;
  fixed_assets_net_irt?: number;
  current_assets_irt?: number;
  non_current_assets_irt?: number;
  total_assets_irt: number;
  accounts_payable_irt: number;
  payable_cheques_irt: number;
  payroll_liabilities_irt?: number;
  contract_liabilities_irt?: number;
  vat_payable_irt: number;
  income_tax_payable_irt?: number;
  severance_reserve_irt?: number;
  current_liabilities_irt?: number;
  non_current_liabilities_irt?: number;
  total_liabilities_irt: number;
  paid_in_capital_irt?: number;
  legal_reserve_irt?: number;
  retained_earnings_irt?: number;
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

// --- v3.0.0 Nero Corporate ERP & Cash Flow Types ---

export interface CostCenter {
  id: string;
  code: string;
  name: string;
  manager_name?: string | null;
  monthly_budget_irt: number;
  color: string;
  is_active: boolean;
  notes?: string | null;
  created_at: string;
}

export interface CostCenterReportRow {
  cost_center_id: string;
  code: string;
  name: string;
  manager_name?: string | null;
  color: string;
  monthly_budget_irt: number;
  revenue_irt: number;
  expenses_irt: number;
  payroll_cost_irt: number;
  total_cost_irt: number;
  net_contribution_irt: number;
  budget_utilization_percent: number;
  variance_irt: number;
}

export interface Employee {
  id: string;
  employee_code: string;
  full_name: string;
  national_id?: string | null;
  role_title: string;
  department: string;
  cost_center_id?: string | null;
  cost_center_name?: string | null;
  base_salary_irt: number;
  housing_allowance_irt: number;
  food_allowance_irt: number;
  children_count: number;
  other_allowance_irt: number;
  insurance_employee_pct: number;
  insurance_employer_pct: number;
  tax_exempt_monthly_irt: number;
  bank_sheba?: string | null;
  hire_date: string;
  jalali_hire_date: string;
  is_active: boolean;
  notes?: string | null;
  created_at: string;
  est_gross_irt: number;
  est_employee_insurance_irt: number;
  est_employer_insurance_irt: number;
  est_tax_irt: number;
  est_net_irt: number;
}

export interface PayrollItem {
  id: string;
  run_id: string;
  employee_id: string;
  employee_name: string;
  employee_code: string;
  role_title: string;
  department: string;
  cost_center_id?: string | null;
  base_salary_irt: number;
  allowances_irt: number;
  overtime_bonus_irt: number;
  gross_salary_irt: number;
  employee_insurance_irt: number;
  employer_insurance_irt: number;
  income_tax_irt: number;
  other_deductions_irt: number;
  net_salary_irt: number;
}

export interface PayrollRun {
  id: string;
  jalali_month: string;
  run_date: string;
  jalali_run_date: string;
  employee_count: number;
  total_gross_irt: number;
  total_employee_insurance_irt: number;
  total_employer_insurance_irt: number;
  total_tax_irt: number;
  total_deductions_irt: number;
  total_net_irt: number;
  total_company_cost_irt: number;
  status: 'posted' | 'paid';
  account_id?: string | null;
  journal_entry_id?: string | null;
  notes?: string | null;
  created_at: string;
  items: PayrollItem[];
}

export interface FixedAsset {
  id: string;
  asset_code: string;
  name: string;
  category: string;
  cost_center_id?: string | null;
  cost_center_name?: string | null;
  purchase_date: string;
  jalali_purchase_date: string;
  purchase_cost_irt: number;
  salvage_value_irt: number;
  useful_life_months: number;
  depreciation_method: 'straight_line' | 'declining_balance';
  monthly_depreciation_irt: number;
  accumulated_depreciation_irt: number;
  book_value_irt: number;
  last_depreciated_month?: string | null;
  status: 'active' | 'fully_depreciated' | 'disposed';
  notes?: string | null;
  created_at: string;
}

export interface PettyCashFund {
  id: string;
  name: string;
  custodian_name: string;
  cost_center_id?: string | null;
  cost_center_name?: string | null;
  imprest_limit_irt: number;
  current_balance_irt: number;
  pending_vouchers_count: number;
  pending_vouchers_irt: number;
  is_active: boolean;
  notes?: string | null;
  created_at: string;
}

export interface PettyCashVoucher {
  id: string;
  fund_id: string;
  fund_name: string;
  voucher_number: string;
  title: string;
  amount_irt: number;
  gl_code: string;
  cost_center_id?: string | null;
  cost_center_name?: string | null;
  voucher_date: string;
  jalali_date: string;
  status: 'pending' | 'approved' | 'rejected';
  receipt_ref?: string | null;
  notes?: string | null;
  journal_entry_id?: string | null;
  reviewed_by?: string | null;
  reviewed_at?: string | null;
  created_at: string;
}

export interface Shareholder {
  id: string;
  full_name: string;
  national_id?: string | null;
  share_percent: number;
  contributed_capital_irt: number;
  role_title: string;
  phone?: string | null;
  notes?: string | null;
  created_at: string;
}

export interface FiscalClosing {
  id: string;
  fiscal_year_label: string;
  closing_date: string;
  jalali_closing_date: string;
  total_revenue_irt: number;
  total_cogs_irt: number;
  total_expenses_irt: number;
  net_profit_irt: number;
  legal_reserve_irt?: number;
  tax_provision_irt?: number;
  journal_entry_id?: string | null;
  notes?: string | null;
  closed_by: string;
  created_at: string;
}

export interface CashFlowStatement {
  from_date: string;
  to_date: string;
  from_jalali: string;
  to_jalali: string;
  operating_inflow_irt: number;
  operating_outflow_irt: number;
  net_operating_irt: number;
  investing_inflow_irt: number;
  investing_outflow_irt: number;
  net_investing_irt: number;
  financing_inflow_irt: number;
  financing_outflow_irt: number;
  net_financing_irt: number;
  net_cash_change_irt: number;
  ending_cash_and_banks_irt: number;
}

export interface QuarterlyTaxPartyRow {
  party_name: string;
  national_id?: string | null;
  economic_code?: string | null;
  invoice_count: number;
  taxable_amount_irt: number;
  vat_amount_irt: number;
  total_amount_irt: number;
}

export interface QuarterlyTaxReport {
  from_date: string;
  to_date: string;
  from_jalali: string;
  to_jalali: string;
  total_sales_taxable_irt: number;
  total_sales_vat_irt: number;
  total_purchases_taxable_irt: number;
  total_purchases_vat_irt: number;
  net_vat_payable_irt: number;
  payroll_tax_withheld_irt: number;
  social_security_total_irt: number;
  sales_by_party: QuarterlyTaxPartyRow[];
  purchases_by_party: QuarterlyTaxPartyRow[];
}

export interface CorporateSummary {
  jalali_today: string;
  current_jalali_month: string;
  month_name: string;
  cash_and_banks_irt: number;
  petty_cash_total_irt: number;
  fixed_assets_book_value_irt: number;
  active_employees_count: number;
  monthly_payroll_cost_irt: number;
  monthly_revenue_irt: number;
  monthly_expenses_irt: number;
  monthly_net_profit_irt: number;
  pending_petty_vouchers_count: number;
  pending_petty_vouchers_irt: number;
  total_receivables_irt: number;
  total_payables_irt: number;
  net_vat_payable_irt: number;
  total_shareholders_capital_irt: number;
  cost_centers_count: number;
  cost_center_report: CostCenterReportRow[];
  recent_payroll_runs: PayrollRun[];
  recent_closings: FiscalClosing[];
}

// v3.1.0 Iranian National Accounting Standards (1-43 — سازمان حسابرسی)
export interface IranianStandardItem {
  number: number;
  title_fa: string;
  revision_fa: string;
  category: 'presentation' | 'revenue_inventory' | 'assets_fx' | 'payroll_tax_equity' | 'specialized';
  status: 'compliant' | 'action_recommended' | 'superseded' | 'specialized_manual_gl';
  applies_to_edition: boolean;
  gl_codes: string[];
  detail_fa: string;
}

export interface StandardsQuickActions {
  fx_accounts_count: number;
  estimated_fx_revaluation_diff_irt: number;
  estimated_severance_total_irt: number;
  recorded_severance_reserve_irt: number;
  estimated_severance_gap_irt: number;
  estimated_tax_base_irt: number;
  estimated_tax_provision_25pct_irt: number;
  recorded_tax_provision_irt: number;
  lcnrv_affected_products_count: number;
  estimated_lcnrv_writedown_irt: number;
  active_contracts_count: number;
  pending_contract_liability_irt: number;
  current_legal_reserve_irt: number;
  legal_reserve_cap_irt: number;
}

export interface IranianStandardsReport {
  edition: string;
  checked_at_jalali: string;
  total_official_standards: number;
  applicable_count: number;
  compliant_count: number;
  action_recommended_count: number;
  superseded_count: number;
  specialized_count: number;
  compliance_percent: number;
  effective_note_fa: string;
  quick_actions: StandardsQuickActions;
  standards: IranianStandardItem[];
}

export interface FxRevaluationResult {
  entry_date: string;
  jalali_date: string;
  accounts_revalued: number;
  total_gain_irt: number;
  total_loss_irt: number;
  net_effect_irt: number;
  journal_entry_id?: string | null;
}

export interface SeveranceAccrualResult {
  as_of_date: string;
  jalali_date: string;
  employees_count: number;
  target_reserve_irt: number;
  previous_reserve_irt: number;
  adjustment_posted_irt: number;
  journal_entry_id?: string | null;
}

export interface TaxProvisionResult {
  as_of_date: string;
  jalali_date: string;
  taxable_profit_irt: number;
  tax_rate_percent: number;
  target_provision_irt: number;
  previous_provision_irt: number;
  adjustment_posted_irt: number;
  journal_entry_id?: string | null;
}

export interface InventoryLcnrvItem {
  product_id: string;
  sku: string;
  name: string;
  stock_qty: number;
  avg_cost: number;
  nrv_price: number;
  writedown_irt: number;
}

export interface InventoryLcnrvResult {
  as_of_date: string;
  jalali_date: string;
  affected_items: InventoryLcnrvItem[];
  target_reserve_irt: number;
  previous_reserve_irt: number;
  adjustment_posted_irt: number;
  journal_entry_id?: string | null;
}

export interface ContractObligation {
  id: string;
  contract_id: string;
  title: string;
  allocated_price_irt: number;
  satisfaction_method: 'point_in_time' | 'over_time';
  progress_percent: number;
  recognized_irt: number;
  status: 'pending' | 'partial' | 'satisfied';
  satisfied_date?: string | null;
  jalali_satisfied_date?: string | null;
  journal_entry_id?: string | null;
  sort_order: number;
  created_at: string;
}

export interface RevenueContract {
  id: string;
  contract_number: string;
  party_id?: string | null;
  customer_name: string;
  title: string;
  total_price_irt: number;
  advance_received_irt: number;
  recognized_revenue_irt: number;
  deferred_liability_irt: number;
  start_date: string;
  jalali_start_date: string;
  end_date?: string | null;
  status: 'active' | 'completed' | 'cancelled';
  notes?: string | null;
  obligations: ContractObligation[];
  created_at: string;
}

// v4.0.0 Complete Accounting Workbenches
export interface BankStatementRowInput {
  date: string;
  amount_irt: number;
  direction: 'credit' | 'debit';
  reference?: string;
  description: string;
}

export interface ReconcileMatchedPair {
  statement_index: number;
  statement_date: string;
  statement_amount_irt: number;
  transaction_ids: string[];
  ledger_amount_irt: number;
  diff_irt: number;
  match_type: 'exact' | 'fee_tolerance' | 'shaparak_split_1_to_n' | string;
}

export interface AutoReconcileResult {
  account_id: string;
  account_name: string;
  total_statement_rows: number;
  matched_count: number;
  marked_reconciled_count: number;
  matched_pairs: ReconcileMatchedPair[];
  unmatched_bank_items: BankStatementRowInput[];
  unmatched_ledger_tx_ids: string[];
  deposits_in_transit_irt: number;
  outstanding_payments_irt: number;
  unrecorded_bank_credits_irt: number;
  unrecorded_bank_debits_irt: number;
  book_balance_irt: number;
  adjusted_book_balance_irt: number;
  statement_balance_irt?: number | null;
  adjusted_bank_balance_irt?: number | null;
  proof_difference_irt: number;
  proof_balanced: boolean;
}

export interface RasGiriItemBreakdown {
  label: string;
  amount_irt: number;
  due_jalali: string;
  days_from_base: number;
  weight_pct: number;
  present_value_irt: number;
}

export interface RasGiriResult {
  base_jalali: string;
  count: number;
  total_amount_irt: number;
  weighted_average_days: number;
  ras_jalali_date: string;
  ras_iso_date: string;
  monthly_discount_rate_pct: number;
  total_present_value_irt: number;
  total_discount_cost_irt: number;
  items: RasGiriItemBreakdown[];
}

export interface FreelanceArt131TaxReport {
  jalali_year: number;
  gross_income_irt: number;
  deductible_expenses_irt: number;
  net_taxable_profit_irt: number;
  art101_exemption_irt: number;
  taxable_base_irt: number;
  estimated_annual_tax_irt: number;
  effective_rate_pct: number;
  recommended_monthly_reserve_irt: number;
  brackets: {
    label: string;
    rate_pct: number;
    bracket_amount_irt: number;
    tax_irt: number;
  }[];
}

export interface VatReturnReport {
  from_jalali: string;
  to_jalali: string;
  taxable_sales_irt: number;
  exempt_sales_irt: number;
  output_vat_irt: number;
  total_input_vat_irt: number;
  deductible_ratio_pct: number;
  deductible_input_vat_irt: number;
  non_deductible_input_vat_irt: number;
  prior_credit_irt: number;
  net_vat_payable_irt: number;
  carry_forward_credit_irt: number;
  journal_entry_id?: string | null;
}

export interface LeaseScheduleRow {
  month: number;
  opening_liability_irt: number;
  interest_irt: number;
  payment_irt: number;
  principal_irt: number;
  closing_liability_irt: number;
  rou_amortization_irt: number;
  closing_rou_nbv_irt: number;
}

export interface LeaseScheduleReport {
  asset_title: string;
  initial_rou_and_liability_irt: number;
  total_payments_irt: number;
  total_interest_irt: number;
  monthly_rou_amortization_irt: number;
  rows: LeaseScheduleRow[];
}

export interface AssetImpairmentResult {
  asset_id: string;
  asset_name: string;
  carrying_amount_irt: number;
  recoverable_amount_irt: number;
  impairment_loss_irt: number;
  impaired: boolean;
  journal_entry_id?: string | null;
}

export interface PersonalPortfolioReport {
  total_assets_irt: number;
  liquid_irt: number;
  hedge_fx_gold_irt: number;
  savings_irt: number;
  slices: {
    asset_class: string;
    label: string;
    amount_irt: number;
    share_pct: number;
    account_count: number;
  }[];
  due_recurring_count: number;
  due_recurring_total_irt: number;
}

// --- v4.1.0 Pure-Algorithm Precision Types ---

export interface IranValidationResult {
  kind: string;
  normalized: string;
  valid: boolean;
  bank_name?: string | null;
  message_fa: string;
}

export interface MathEvalResult {
  input: string;
  normalized_expr: string;
  value: number;
  rounded_irt: number;
}

export interface StatutoryBenefitsInput {
  monthly_base_salary_irt: number;
  days_worked_in_year: number;
  year_days?: number;
  statutory_min_daily_wage_irt?: number;
  years_of_service?: number;
  eid_annual_tax_exempt_irt?: number;
}

export interface StatutoryBenefitsResult {
  daily_base_wage_irt: number;
  eid_raw_irt: number;
  eid_statutory_cap_irt: number;
  eid_gross_irt: number;
  eid_tax_irt: number;
  eid_net_irt: number;
  annual_severance_irt: number;
  total_accrued_severance_irt: number;
  total_payable_net_irt: number;
  legal_basis_fa: string;
}

export interface BenfordDigitStat {
  digit: number;
  observed_count: number;
  observed_pct: number;
  expected_pct: number;
  diff_pct: number;
}

export interface BenfordReport {
  sample_size: number;
  sufficient_sample: boolean;
  chi_square: number;
  mad: number;
  conformity: string;
  conformity_fa: string;
  digits: BenfordDigitStat[];
}

export interface ForensicFinding {
  code: string;
  severity: 'high' | 'medium' | 'low' | 'info';
  title_fa: string;
  detail_fa: string;
  affected_ids: string[];
  amount_irt: number;
}

export interface FinancialRatios {
  current_ratio?: number | null;
  cash_ratio?: number | null;
  quick_ratio?: number | null;
  working_capital_irt?: number;
  debt_to_equity?: number | null;
  gross_margin_pct: number;
  net_margin_pct: number;
  operating_cashflow_ratio?: number | null;
  receivables_share_pct: number;
  altman_z_double_prime?: number | null;
  altman_zone_fa?: string | null;
  dso_days?: number | null;
  dio_days?: number | null;
  dpo_days?: number | null;
  cash_conversion_cycle_days?: number | null;
}

export interface ForensicAuditReport {
  audited_at_jalali: string;
  score: number;
  grade: string;
  transactions_analyzed: number;
  benford: BenfordReport;
  benford_second_digit?: BenfordReport;
  findings: ForensicFinding[];
  ratios: FinancialRatios;
}

export interface AutoRule {
  id: string;
  pattern: string;
  match_kind: 'contains' | 'starts_with' | 'exact';
  target_kind?: 'income' | 'expense' | 'transfer' | null;
  category_id?: string | null;
  category_name?: string | null;
  account_id?: string | null;
  account_name?: string | null;
  clean_title?: string | null;
  hit_count: number;
  created_at: string;
}

export interface UpsertAutoRuleInput {
  pattern: string;
  match_kind?: 'contains' | 'starts_with' | 'exact';
  target_kind?: 'income' | 'expense' | 'transfer';
  category_id?: string;
  account_id?: string;
  clean_title?: string;
}

// --- v4.2.0 Institutional Quantitative Types ---

export interface DetectedRecurringPattern {
  normalized_title: string;
  display_title: string;
  kind: 'expense' | 'income';
  frequency: 'weekly' | 'biweekly' | 'monthly' | 'quarterly' | 'yearly';
  frequency_fa: string;
  avg_interval_days: number;
  avg_amount_irt: number;
  occurrences: number;
  last_occurred_iso: string;
  last_occurred_jalali: string;
  predicted_next_iso: string;
  predicted_next_jalali: string;
  confidence: number;
  already_tracked: boolean;
}

export interface CategorySuggestion {
  category_id: string;
  category_name: string;
  score_pct: number;
  source: string;
}

export interface SmartClassifyResult {
  best_category_id?: string | null;
  best_category_name?: string | null;
  confidence: number;
  tier: string;
  reason_fa: string;
  suggestions: CategorySuggestion[];
}

export interface XirrResult {
  annual_irr_pct: number;
  npv_at_zero_irt: number;
  total_invested_irt: number;
  total_returned_irt: number;
  profit_multiple: number;
  iterations: number;
  converged: boolean;
}

export interface DebtPayoffOrderRow {
  title: string;
  initial_balance_irt: number;
  annual_rate_pct: number;
  paid_off_month: number;
  total_interest_paid_irt: number;
}

export interface DebtStrategySummary {
  strategy: string;
  total_months: number;
  total_interest_paid_irt: number;
  total_paid_irt: number;
  payoff_order: DebtPayoffOrderRow[];
}

export interface DebtOptimizeResult {
  monthly_budget_irt: number;
  total_principal_irt: number;
  avalanche: DebtStrategySummary;
  snowball: DebtStrategySummary;
  recommended_strategy: 'avalanche' | 'snowball';
  interest_saved_by_avalanche_irt: number;
  months_saved_by_avalanche: number;
  advice_fa: string;
}

export interface SkuOptimizationRow {
  product_id: string;
  sku: string;
  name: string;
  category: string;
  stock_qty: number;
  avg_cost: number;
  sell_price: number;
  stock_value_irt: number;
  revenue_60d_irt: number;
  units_sold_60d: number;
  daily_velocity: number;
  days_of_stock_left?: number | null;
  abc_class: 'A' | 'B' | 'C';
  reorder_point_qty: number;
  eoq_qty: number;
  suggested_order_qty: number;
  status: 'reorder_now' | 'watch' | 'healthy' | 'dead_stock';
  status_fa: string;
}

export interface InventoryOptimizationReport {
  analyzed_at_jalali: string;
  total_skus: number;
  class_a_count: number;
  class_b_count: number;
  class_c_count: number;
  reorder_urgent_count: number;
  dead_stock_count: number;
  dead_stock_capital_irt: number;
  total_suggested_restock_cost_irt: number;
  items: SkuOptimizationRow[];
}
