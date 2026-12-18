import { APP_META } from './edition';
import type {
  Account,
  AccountReconciliation,
  AgentKey,
  AgentPolicy,
  AgentProposal,
  AiProviderConfig,
  AiThread,
  AppSettings,
  AssetImpairmentResult,
  AuditLogEntry,
  AutoReconcileResult,
  AutoRule,
  BalanceSheetReport,
  Budget,
  BusinessInvoice,
  BusinessSummary,
  CashFlowStatement,
  CashflowForecast,
  Category,
  Cheque,
  Client,
  CorporateSummary,
  CostCenter,
  CostCenterReportRow,
  Debt,
  DebtOptimizeResult,
  DetectedRecurringPattern,
  EditionInfo,
  Employee,
  ExchangeRate,
  FinancialInsights,
  FinancialOverview,
  FiscalClosing,
  FixedAsset,
  ForensicAuditReport,
  FreelanceAnalytics,
  FreelanceArt131TaxReport,
  FxRevaluationResult,
  GlAccount,
  ImportBatch,
  ImportItem,
  IncomeStatementReport,
  InventoryLcnrvResult,
  InventoryOptimizationReport,
  Invoice,
  IranValidationResult,
  IranianStandardsReport,
  JournalEntry,
  LeaseScheduleReport,
  LedgerIntegrityReport,
  MathEvalResult,
  MonthCategoryComparison,
  ParsedPersianTx,
  ParsedSmsItem,
  Party,
  PayrollRun,
  PersonalPortfolioReport,
  PersonalSummary,
  PettyCashFund,
  PettyCashVoucher,
  Product,
  Project,
  ProjectMilestone,
  ProjectProfitability,
  QuarterlyTaxReport,
  RasGiriResult,
  ReceiptOcrResult,
  RecurringBill,
  RevenueContract,
  SavingsGoal,
  SeveranceAccrualResult,
  Shareholder,
  SmartClassifyResult,
  StatutoryBenefitsInput,
  StatutoryBenefitsResult,
  StockMovement,
  StoredAiMessage,
  TaxProvisionResult,
  ToolSpec,
  ToolTraceItem,
  Transaction,
  TrialBalanceReport,
  UpsertAutoRuleInput,
  VatReturnReport,
  WebhookConfig,
  XirrResult,
} from './types';

export function getApiBase(): string {
  if (typeof window !== 'undefined') {
    const w = window as unknown as { __TAURI_INTERNALS__?: unknown; __NERO_API_BASE__?: string };
    if (w.__NERO_API_BASE__) return w.__NERO_API_BASE__;
    if (
      w.__TAURI_INTERNALS__ ||
      window.location.protocol === 'tauri:' ||
      window.location.hostname === 'tauri.localhost' ||
      window.location.hostname.endsWith('.localhost')
    ) {
      return `http://127.0.0.1:${APP_META.defaultPort}`;
    }
  }
  return '';
}

/**
 * Tauri v2 WebView2-safe file download helper (fetches from local API as Blob
 * and triggers a same-origin object URL download so WebView2 NEVER navigates away!).
 */
export async function downloadFromApi(path: string, filename: string): Promise<void> {
  const res = await fetch(`${getApiBase()}${path}`);
  if (!res.ok) {
    throw new Error(`خطا در دانلود فایل (${res.status})`);
  }
  const blob = await res.blob();
  const url = URL.createObjectURL(blob);
  const a = document.createElement('a');
  a.href = url;
  a.download = filename;
  document.body.appendChild(a);
  a.click();
  document.body.removeChild(a);
  setTimeout(() => URL.revokeObjectURL(url), 4000);
}

async function req<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${getApiBase()}${path}`, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  });
  if (!res.ok) {
    let msg = `خطای سرور (${res.status})`;
    try {
      const data = await res.json();
      if (data?.error) msg = data.error;
    } catch {
      // ignore
    }
    throw new Error(msg);
  }
  return res.json() as Promise<T>;
}

export const api = {
  health: () => req<{ status: string; version: string; port: number; mcp_endpoint: string; openapi_url: string; sse_url: string }>('/api/v1/health'),
  bootstrap: () =>
    req<{
      edition_info?: EditionInfo;
      overview: FinancialOverview;
      insights: FinancialInsights;
      personal_summary: PersonalSummary | null;
      business_summary?: BusinessSummary | null;
      corporate_summary?: CorporateSummary | null;
      cost_centers?: CostCenter[];
      ledger_integrity?: LedgerIntegrityReport | null;
      month_comparison?: MonthCategoryComparison[];
      accounts: Account[];
      categories: Category[];
      clients: Client[];
      projects: Project[];
      products?: Product[];
      parties?: Party[];
      cheques?: Cheque[];
      rates: ExchangeRate[];
      proposals: AgentProposal[];
      ai_providers: AiProviderConfig[];
      settings: AppSettings;
      staged_import_count?: number;
    }>('/api/v1/bootstrap'),
  overview: () => req<FinancialOverview>('/api/v1/overview'),
  personalSummary: () => req<PersonalSummary>('/api/v1/personal/summary'),
  monthComparison: () => req<MonthCategoryComparison[]>('/api/v1/personal/month-comparison'),
  recordSplitExpense: (body: {
    title: string;
    total_amount: number;
    my_share: number;
    account_id: string;
    category_id?: string;
    occurred_at?: string;
    notes?: string;
    participants: { name: string; share_amount: number }[];
  }) => req<{ receivables_created: number }>('/api/v1/personal/split-expense', { method: 'POST', body: JSON.stringify(body) }),
  apply503020Budgets: (monthly_income_irt: number) =>
    req<Budget[]>('/api/v1/personal/budget-50-30-20', { method: 'POST', body: JSON.stringify({ monthly_income_irt }) }),
  projectProfitability: () => req<ProjectProfitability[]>('/api/v1/analytics/project-profitability'),
  insights: () => req<FinancialInsights>('/api/v1/insights'),
  forecast: (body: {
    months: number;
    extra_monthly_income_irt: number;
    expense_reduction_percent: number;
    include_open_invoices: boolean;
  }) => req<CashflowForecast>('/api/v1/forecast', { method: 'POST', body: JSON.stringify(body) }),
  freelanceAnalytics: () => req<FreelanceAnalytics>('/api/v1/analytics/freelance'),

  // Rates
  listRates: () => req<ExchangeRate[]>('/api/v1/rates'),
  upsertRate: (currency: string, rate_to_irt: number) =>
    req<ExchangeRate>('/api/v1/rates', { method: 'POST', body: JSON.stringify({ currency, rate_to_irt }) }),

  // Accounts
  listAccounts: (includeArchived = false) =>
    req<Account[]>(`/api/v1/accounts?include_archived=${includeArchived}`),
  createAccount: (body: Record<string, unknown>) =>
    req('/api/v1/accounts', { method: 'POST', body: JSON.stringify(body) }),
  updateAccount: (id: string, body: Record<string, unknown>) =>
    req<Account>(`/api/v1/accounts/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteAccount: (id: string) =>
    req(`/api/v1/accounts/${id}`, { method: 'DELETE' }),

  // Categories
  listCategories: (kind?: string) =>
    req<Category[]>(`/api/v1/categories${kind ? `?kind=${kind}` : ''}`),
  createCategory: (body: { name: string; kind: 'income' | 'expense'; icon: string; color: string }) =>
    req<Category>('/api/v1/categories', { method: 'POST', body: JSON.stringify(body) }),
  deleteCategory: (id: string) => req(`/api/v1/categories/${id}`, { method: 'DELETE' }),

  // Transactions
  listTransactions: (params?: Record<string, string | number | undefined>) => {
    const qs = new URLSearchParams();
    if (params) {
      Object.entries(params).forEach(([k, v]) => {
        if (v !== undefined && v !== '' && v !== 'all') qs.set(k, String(v));
      });
    }
    const q = qs.toString();
    return req<Transaction[]>(`/api/v1/transactions${q ? `?${q}` : ''}`);
  },
  createTransaction: (body: Record<string, unknown>) =>
    req('/api/v1/transactions', { method: 'POST', body: JSON.stringify(body) }),
  updateTransaction: (id: string, body: Record<string, unknown>) =>
    req(`/api/v1/transactions/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  importTransactionsBatch: (items: Record<string, unknown>[], reason?: string) =>
    req<{ total: number; executed: number; proposed: number; failed: number }>('/api/v1/transactions/batch', {
      method: 'POST',
      body: JSON.stringify({ items, reason }),
    }),
  transferFunds: (body: Record<string, unknown>) =>
    req('/api/v1/transactions/transfer', { method: 'POST', body: JSON.stringify(body) }),
  deleteTransaction: (id: string) =>
    req(`/api/v1/transactions/${id}`, { method: 'DELETE' }),
  parsePersian: (text: string) =>
    req<ParsedPersianTx>('/api/v1/nlp/parse', { method: 'POST', body: JSON.stringify({ text }) }),
  parseSmsBulk: (text: string) =>
    req<ParsedSmsItem[]>('/api/v1/nlp/parse-sms', { method: 'POST', body: JSON.stringify({ text }) }),

  // Freelance
  listClients: () => req<Client[]>('/api/v1/clients'),
  createClient: (body: Record<string, unknown>) =>
    req('/api/v1/clients', { method: 'POST', body: JSON.stringify(body) }),
  listProjects: () => req<Project[]>('/api/v1/projects'),
  createProject: (body: Record<string, unknown>) =>
    req('/api/v1/projects', { method: 'POST', body: JSON.stringify(body) }),
  updateProject: (id: string, body: Record<string, unknown>) =>
    req<Project>(`/api/v1/projects/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteProject: (id: string) => req(`/api/v1/projects/${id}`, { method: 'DELETE' }),
  listInvoices: () => req<Invoice[]>('/api/v1/invoices'),
  createInvoice: (body: Record<string, unknown>) =>
    req('/api/v1/invoices', { method: 'POST', body: JSON.stringify(body) }),
  deleteInvoice: (id: string) => req(`/api/v1/invoices/${id}`, { method: 'DELETE' }),
  payInvoice: (id: string, body: { account_id: string; amount?: number; notes?: string }) =>
    req(`/api/v1/invoices/${id}/pay`, { method: 'POST', body: JSON.stringify(body) }),

  // Budgets, Goals, Debts, Recurring
  listBudgets: (jalaliMonth?: string) =>
    req<Budget[]>(`/api/v1/budgets${jalaliMonth ? `?jalali_month=${encodeURIComponent(jalaliMonth)}` : ''}`),
  setBudget: (body: { category_id: string; limit_amount: number; jalali_month?: string }) =>
    req('/api/v1/budgets', { method: 'POST', body: JSON.stringify(body) }),
  deleteBudget: (id: string) => req(`/api/v1/budgets/${id}`, { method: 'DELETE' }),
  listGoals: () => req<SavingsGoal[]>('/api/v1/goals'),
  createGoal: (body: Record<string, unknown>) =>
    req<SavingsGoal>('/api/v1/goals', { method: 'POST', body: JSON.stringify(body) }),
  deleteGoal: (id: string) => req(`/api/v1/goals/${id}`, { method: 'DELETE' }),
  contributeGoal: (id: string, amount: number) =>
    req<SavingsGoal>(`/api/v1/goals/${id}/contribute`, { method: 'POST', body: JSON.stringify({ amount }) }),
  listDebts: () => req<Debt[]>('/api/v1/debts'),
  createDebt: (body: Record<string, unknown>) =>
    req('/api/v1/debts', { method: 'POST', body: JSON.stringify(body) }),
  deleteDebt: (id: string) => req(`/api/v1/debts/${id}`, { method: 'DELETE' }),
  payDebt: (id: string, body: { account_id: string; amount: number; notes?: string }) =>
    req(`/api/v1/debts/${id}/pay`, { method: 'POST', body: JSON.stringify(body) }),
  listRecurring: () => req<RecurringBill[]>('/api/v1/recurring'),
  createRecurring: (body: Record<string, unknown>) =>
    req<RecurringBill>('/api/v1/recurring', { method: 'POST', body: JSON.stringify(body) }),
  deleteRecurring: (id: string) => req(`/api/v1/recurring/${id}`, { method: 'DELETE' }),
  payRecurring: (id: string, account_id?: string) =>
    req(`/api/v1/recurring/${id}/pay`, { method: 'POST', body: JSON.stringify({ account_id }) }),

  // Sayad Cheques
  listCheques: (status?: string) =>
    req<Cheque[]>(`/api/v1/cheques${status ? `?status=${status}` : ''}`),
  createCheque: (body: Record<string, unknown>) =>
    req('/api/v1/cheques', { method: 'POST', body: JSON.stringify(body) }),
  clearCheque: (id: string, body?: { account_id?: string; notes?: string }) =>
    req(`/api/v1/cheques/${id}/clear`, { method: 'POST', body: JSON.stringify(body ?? {}) }),
  updateChequeStatus: (id: string, status: string) =>
    req<Cheque>(`/api/v1/cheques/${id}`, { method: 'PATCH', body: JSON.stringify({ status }) }),
  deleteCheque: (id: string) => req(`/api/v1/cheques/${id}`, { method: 'DELETE' }),

  // Freelance Project Milestones
  listMilestones: (projectId?: string) =>
    req<ProjectMilestone[]>(`/api/v1/milestones${projectId ? `?project_id=${encodeURIComponent(projectId)}` : ''}`),
  createMilestone: (body: Record<string, unknown>) =>
    req('/api/v1/milestones', { method: 'POST', body: JSON.stringify(body) }),
  updateMilestone: (id: string, body: Record<string, unknown>) =>
    req<ProjectMilestone>(`/api/v1/milestones/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  payMilestone: (id: string, body: { account_id: string; notes?: string }) =>
    req(`/api/v1/milestones/${id}/pay`, { method: 'POST', body: JSON.stringify(body) }),
  deleteMilestone: (id: string) => req(`/api/v1/milestones/${id}`, { method: 'DELETE' }),
  convertMilestoneToInvoice: (id: string) =>
    req<Invoice>(`/api/v1/milestones/${id}/create-invoice`, { method: 'POST', body: '{}' }),

  // Agent Hub
  listAgentTools: () =>
    req<{ tools: ToolSpec[]; resources: { uri: string; name: string; description: string }[]; prompts: { name: string; description: string }[] }>('/api/v1/agent/tools'),
  executeAgentTool: (tool: string, argumentsObj: Record<string, unknown>) =>
    req('/api/v1/agent/execute', { method: 'POST', body: JSON.stringify({ tool, arguments: argumentsObj }) }),
  listProposals: (status?: string) =>
    req<AgentProposal[]>(`/api/v1/agent/proposals${status ? `?status=${status}` : ''}`),
  approveProposal: (id: string) =>
    req<AgentProposal>(`/api/v1/agent/proposals/${id}/approve`, { method: 'POST', body: '{}' }),
  rejectProposal: (id: string) =>
    req<AgentProposal>(`/api/v1/agent/proposals/${id}/reject`, { method: 'POST', body: '{}' }),
  listAgentKeys: () => req<AgentKey[]>('/api/v1/agent/keys'),
  createAgentKey: (body: { name: string; policy: AgentPolicy; auto_limit_irt: number }) =>
    req<AgentKey>('/api/v1/agent/keys', { method: 'POST', body: JSON.stringify(body) }),
  updateAgentKey: (id: string, body: { policy: AgentPolicy; auto_limit_irt?: number; is_active?: boolean }) =>
    req(`/api/v1/agent/keys/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteAgentKey: (id: string) =>
    req(`/api/v1/agent/keys/${id}`, { method: 'DELETE' }),
  listWebhooks: () => req<WebhookConfig[]>('/api/v1/agent/webhooks'),
  createWebhook: (body: { name: string; url: string; events: string[]; secret?: string }) =>
    req<WebhookConfig>('/api/v1/agent/webhooks', { method: 'POST', body: JSON.stringify(body) }),
  deleteWebhook: (id: string) =>
    req(`/api/v1/agent/webhooks/${id}`, { method: 'DELETE' }),
  listAuditLogs: (limit = 80) => req<AuditLogEntry[]>(`/api/v1/audit?limit=${limit}`),

  // AI Copilot, Vision OCR & Persistent Threads
  aiChat: (body: { messages: { role: string; content: string }[]; provider_id?: string; thread_id?: string; auto_execute?: boolean }) =>
    req<{ reply: string; model: string; provider_name: string; used_fallback: boolean; tool_traces: ToolTraceItem[] }>(
      '/api/v1/ai/chat',
      { method: 'POST', body: JSON.stringify(body) }
    ),
  parseReceiptImage: (body: { image_base64: string; mime_type: string; provider_id?: string }) =>
    req<ReceiptOcrResult>('/api/v1/ai/parse-receipt', { method: 'POST', body: JSON.stringify(body) }),
  listAiThreads: () => req<AiThread[]>('/api/v1/ai/threads'),
  createAiThread: (title: string, provider_id?: string) =>
    req<AiThread>('/api/v1/ai/threads', { method: 'POST', body: JSON.stringify({ title, provider_id }) }),
  getAiThreadMessages: (id: string) => req<StoredAiMessage[]>(`/api/v1/ai/threads/${id}/messages`),
  deleteAiThread: (id: string) => req(`/api/v1/ai/threads/${id}`, { method: 'DELETE' }),
  listAiProviders: () => req<AiProviderConfig[]>('/api/v1/ai/providers'),
  saveAiProvider: (body: Record<string, unknown>) =>
    req<AiProviderConfig>('/api/v1/ai/providers', { method: 'POST', body: JSON.stringify(body) }),
  deleteAiProvider: (id: string) =>
    req(`/api/v1/ai/providers/${id}`, { method: 'DELETE' }),
  testAiProvider: (id: string) =>
    req<{ ok: boolean; message: string; models: string[] }>(`/api/v1/ai/providers/${id}/test`, { method: 'POST' }),

  // Settings & Workspace
  getSettings: () => req<AppSettings>('/api/v1/settings'),
  saveSettings: (settings: AppSettings) =>
    req<AppSettings>('/api/v1/settings', { method: 'PUT', body: JSON.stringify(settings) }),
  resetWorkspace: (
    load_demo: boolean,
    preset?: 'personal_demo' | 'freelance_demo' | 'business_demo' | 'corporate_demo' | 'empty',
    workspace_mode?: 'personal' | 'freelance' | 'business' | 'corporate'
  ) =>
    req('/api/v1/workspace/reset', {
      method: 'POST',
      body: JSON.stringify({ load_demo, preset, workspace_mode }),
    }),
  exportJson: () => req<unknown>('/api/v1/export/json'),
  restoreJsonBackup: (snapshot: unknown) =>
    req<{ ok: boolean; accounts: number; transactions: number; cheques: number }>('/api/v1/import/restore-json', {
      method: 'POST',
      body: JSON.stringify(snapshot),
    }),

  // Smart Import & Triage Studio
  listImportBatches: () => req<ImportBatch[]>('/api/v1/import/batches'),
  createImportBatch: (name: string, source_type = 'mixed') =>
    req<ImportBatch>('/api/v1/import/batches', { method: 'POST', body: JSON.stringify({ name, source_type }) }),
  deleteImportBatch: (id: string) => req(`/api/v1/import/batches/${id}`, { method: 'DELETE' }),
  listImportItems: (batchId: string) => req<ImportItem[]>(`/api/v1/import/batches/${batchId}/items`),
  addImportItems: (batchId: string, items: Record<string, unknown>[]) =>
    req<ImportItem[]>(`/api/v1/import/batches/${batchId}/items`, { method: 'POST', body: JSON.stringify({ items }) }),
  uploadFileToBatch: (batchId: string, filename: string, content_base64: string) =>
    req<{
      filename: string;
      detected_format: string;
      added_count: number;
      items: ImportItem[];
      extracted_images: { filename: string; mime_type: string; image_base64: string }[];
      warnings: string[];
    }>(`/api/v1/import/batches/${batchId}/upload-file`, {
      method: 'POST',
      body: JSON.stringify({ filename, content_base64 }),
    }),
  extractImageToBatch: (
    batchId: string,
    body: {
      image_base64: string;
      mime_type: string;
      filename?: string;
      thumbnail_data_url?: string;
      provider_id?: string;
    }
  ) =>
    req<{ ok: boolean; filename: string; model_used: string; message: string; added_count: number; items: ImportItem[] }>(
      `/api/v1/import/batches/${batchId}/extract-image`,
      { method: 'POST', body: JSON.stringify(body) }
    ),
  aiOrganizeBatch: (batchId: string, provider_id?: string) =>
    req<{ updated_count: number; used_llm: boolean; model_used: string; message: string }>(
      `/api/v1/import/batches/${batchId}/ai-organize`,
      { method: 'POST', body: JSON.stringify({ provider_id }) }
    ),
  bulkEditImportItems: (batchId: string, body: Record<string, unknown>) =>
    req<{ ok: boolean; updated_count: number }>(`/api/v1/import/batches/${batchId}/bulk-edit`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  commitImportBatch: (batchId: string, item_ids?: string[]) =>
    req<{ batch_id: string; committed: number; proposed: number; failed: number; errors: string[] }>(
      `/api/v1/import/batches/${batchId}/commit`,
      { method: 'POST', body: JSON.stringify({ item_ids }) }
    ),
  updateImportItem: (itemId: string, body: Record<string, unknown>) =>
    req<ImportItem>(`/api/v1/import/items/${itemId}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteImportItem: (itemId: string) => req(`/api/v1/import/items/${itemId}`, { method: 'DELETE' }),

  // v2.0.0 Pro Double-Entry Accounting
  listGlAccounts: () => req<GlAccount[]>('/api/v1/accounting/gl'),
  listJournalEntries: (limit = 100) => req<JournalEntry[]>(`/api/v1/accounting/journals?limit=${limit}`),
  createManualJournal: (body: {
    entry_date?: string;
    description: string;
    lines: { gl_code: string; description: string; debit_irt: number; credit_irt: number }[];
  }) => req<JournalEntry>('/api/v1/accounting/journals', { method: 'POST', body: JSON.stringify(body) }),
  getTrialBalance: () => req<TrialBalanceReport>('/api/v1/accounting/trial-balance'),
  getIncomeStatement: (fromDate?: string, toDate?: string) => {
    const qs = new URLSearchParams();
    if (fromDate) qs.set('from_date', fromDate);
    if (toDate) qs.set('to_date', toDate);
    const q = qs.toString();
    return req<IncomeStatementReport>(`/api/v1/accounting/income-statement${q ? `?${q}` : ''}`);
  },
  getBalanceSheet: () => req<BalanceSheetReport>('/api/v1/accounting/balance-sheet'),
  getLedgerIntegrity: () => req<LedgerIntegrityReport>('/api/v1/accounting/integrity'),
  listReconciliations: (accountId?: string) =>
    req<AccountReconciliation[]>(
      `/api/v1/accounting/reconciliations${accountId ? `?account_id=${encodeURIComponent(accountId)}` : ''}`
    ),
  reconcileAccount: (body: {
    account_id: string;
    statement_balance: number;
    statement_date?: string;
    tx_ids?: string[];
    post_adjustment?: boolean;
    notes?: string;
  }) => req<AccountReconciliation>('/api/v1/accounting/reconcile', { method: 'POST', body: JSON.stringify(body) }),
  toggleTxReconciled: (txId: string, is_reconciled: boolean) =>
    req(`/api/v1/transactions/${txId}/reconcile`, { method: 'POST', body: JSON.stringify({ is_reconciled }) }),
  setFiscalLockDate: (fiscal_lock_date: string | null) =>
    req<AppSettings>('/api/v1/accounting/fiscal-lock', { method: 'PUT', body: JSON.stringify({ fiscal_lock_date }) }),

  // v2.0.0 Nero Business ERP (POS, Inventory, Stock Card, Parties, Commercial Invoices)
  getBusinessSummary: () => req<BusinessSummary>('/api/v1/business/summary'),
  listProducts: (query?: string, lowStockOnly = false) => {
    const qs = new URLSearchParams();
    if (query) qs.set('query', query);
    if (lowStockOnly) qs.set('low_stock_only', 'true');
    const q = qs.toString();
    return req<Product[]>(`/api/v1/business/products${q ? `?${q}` : ''}`);
  },
  createProduct: (body: Record<string, unknown>) =>
    req<Product>('/api/v1/business/products', { method: 'POST', body: JSON.stringify(body) }),
  updateProduct: (id: string, body: Record<string, unknown>) =>
    req<Product>(`/api/v1/business/products/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteProduct: (id: string) => req(`/api/v1/business/products/${id}`, { method: 'DELETE' }),
  adjustStock: (body: { product_id: string; qty_delta: number; unit_cost?: number; notes?: string }) =>
    req<StockMovement>('/api/v1/business/stock/adjust', { method: 'POST', body: JSON.stringify(body) }),
  listStockMovements: (productId?: string, limit = 100) => {
    const qs = new URLSearchParams({ limit: String(limit) });
    if (productId) qs.set('product_id', productId);
    return req<StockMovement[]>(`/api/v1/business/stock/movements?${qs.toString()}`);
  },
  listParties: (kind?: string) =>
    req<Party[]>(`/api/v1/business/parties${kind ? `?kind=${encodeURIComponent(kind)}` : ''}`),
  createParty: (body: Record<string, unknown>) =>
    req<Party>('/api/v1/business/parties', { method: 'POST', body: JSON.stringify(body) }),
  deleteParty: (id: string) => req(`/api/v1/business/parties/${id}`, { method: 'DELETE' }),
  settlePartyBalance: (
    id: string,
    body: { direction: 'receive' | 'pay'; amount_irt: number; account_id: string; notes?: string }
  ) => req(`/api/v1/business/parties/${id}/settle`, { method: 'POST', body: JSON.stringify(body) }),
  listBusinessInvoices: (kind?: string, limit = 100) => {
    const qs = new URLSearchParams({ limit: String(limit) });
    if (kind && kind !== 'all') qs.set('kind', kind);
    return req<BusinessInvoice[]>(`/api/v1/business/invoices?${qs.toString()}`);
  },
  createBusinessInvoice: (body: Record<string, unknown>) =>
    req<BusinessInvoice>('/api/v1/business/invoices', { method: 'POST', body: JSON.stringify(body) }),
  payBusinessInvoice: (id: string, body: { account_id: string; amount: number; notes?: string }) =>
    req<BusinessInvoice>(`/api/v1/business/invoices/${id}/pay`, { method: 'POST', body: JSON.stringify(body) }),

  // v3.0.0 Cash Flow & Nero Corporate ERP
  getCashFlowStatement: (fromDate?: string, toDate?: string) => {
    const qs = new URLSearchParams();
    if (fromDate) qs.set('from_date', fromDate);
    if (toDate) qs.set('to_date', toDate);
    const q = qs.toString();
    return req<CashFlowStatement>(`/api/v1/accounting/cash-flow${q ? `?${q}` : ''}`);
  },
  getCorporateSummary: () => req<CorporateSummary>('/api/v1/corporate/summary'),
  listCostCenters: () => req<CostCenter[]>('/api/v1/corporate/cost-centers'),
  createCostCenter: (body: Record<string, unknown>) =>
    req<CostCenter>('/api/v1/corporate/cost-centers', { method: 'POST', body: JSON.stringify(body) }),
  deleteCostCenter: (id: string) => req(`/api/v1/corporate/cost-centers/${id}`, { method: 'DELETE' }),
  getCostCenterReport: (jalaliMonth?: string) =>
    req<CostCenterReportRow[]>(
      `/api/v1/corporate/cost-centers/report${jalaliMonth ? `?jalali_month=${encodeURIComponent(jalaliMonth)}` : ''}`
    ),
  listEmployees: (includeInactive = false) =>
    req<Employee[]>(`/api/v1/corporate/employees?include_inactive=${includeInactive}`),
  createEmployee: (body: Record<string, unknown>) =>
    req<Employee>('/api/v1/corporate/employees', { method: 'POST', body: JSON.stringify(body) }),
  updateEmployee: (id: string, body: Record<string, unknown>) =>
    req<Employee>(`/api/v1/corporate/employees/${id}`, { method: 'PATCH', body: JSON.stringify(body) }),
  deleteEmployee: (id: string) => req(`/api/v1/corporate/employees/${id}`, { method: 'DELETE' }),
  listPayrollRuns: () => req<PayrollRun[]>('/api/v1/corporate/payroll'),
  runMonthlyPayroll: (body: Record<string, unknown>) =>
    req<PayrollRun>('/api/v1/corporate/payroll', { method: 'POST', body: JSON.stringify(body) }),
  payPayrollRun: (id: string, body: { account_id: string; notes?: string }) =>
    req<PayrollRun>(`/api/v1/corporate/payroll/${id}/pay`, { method: 'POST', body: JSON.stringify(body) }),
  listFixedAssets: () => req<FixedAsset[]>('/api/v1/corporate/assets'),
  createFixedAsset: (body: Record<string, unknown>) =>
    req<FixedAsset>('/api/v1/corporate/assets', { method: 'POST', body: JSON.stringify(body) }),
  disposeFixedAsset: (id: string) => req(`/api/v1/corporate/assets/${id}`, { method: 'DELETE' }),
  runMonthlyDepreciation: (jalaliMonth?: string) =>
    req<{ jalali_month: string; assets_processed: number; total_depreciation_irt: number; journal_entry_id?: string | null }>(
      '/api/v1/corporate/assets/depreciate',
      { method: 'POST', body: JSON.stringify({ jalali_month: jalaliMonth || undefined }) }
    ),
  listPettyCashFunds: () => req<PettyCashFund[]>('/api/v1/corporate/petty-cash/funds'),
  createPettyCashFund: (body: Record<string, unknown>) =>
    req<PettyCashFund>('/api/v1/corporate/petty-cash/funds', { method: 'POST', body: JSON.stringify(body) }),
  replenishPettyCash: (fundId: string, body: { source_account_id: string; amount_irt: number; notes?: string }) =>
    req<PettyCashFund>(`/api/v1/corporate/petty-cash/funds/${fundId}/replenish`, {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  listPettyCashVouchers: (fundId?: string) =>
    req<PettyCashVoucher[]>(
      `/api/v1/corporate/petty-cash/vouchers${fundId ? `?fund_id=${encodeURIComponent(fundId)}` : ''}`
    ),
  createPettyCashVoucher: (body: Record<string, unknown>) =>
    req<PettyCashVoucher>('/api/v1/corporate/petty-cash/vouchers', { method: 'POST', body: JSON.stringify(body) }),
  reviewPettyCashVoucher: (id: string, approve: boolean) =>
    req<PettyCashVoucher>(`/api/v1/corporate/petty-cash/vouchers/${id}/review`, {
      method: 'POST',
      body: JSON.stringify({ approve }),
    }),
  listShareholders: () => req<Shareholder[]>('/api/v1/corporate/shareholders'),
  createShareholder: (body: Record<string, unknown>) =>
    req<Shareholder>('/api/v1/corporate/shareholders', { method: 'POST', body: JSON.stringify(body) }),
  deleteShareholder: (id: string) => req(`/api/v1/corporate/shareholders/${id}`, { method: 'DELETE' }),
  getQuarterlyTaxReport: (fromDate?: string, toDate?: string) => {
    const qs = new URLSearchParams();
    if (fromDate) qs.set('from_date', fromDate);
    if (toDate) qs.set('to_date', toDate);
    const q = qs.toString();
    return req<QuarterlyTaxReport>(`/api/v1/corporate/tax/quarterly${q ? `?${q}` : ''}`);
  },
  listFiscalClosings: () => req<FiscalClosing[]>('/api/v1/corporate/closings'),
  closeFiscalYear: (body: Record<string, unknown>) =>
    req<FiscalClosing>('/api/v1/corporate/closings', { method: 'POST', body: JSON.stringify(body) }),

  // v3.1.0 Iranian National Accounting Standards (1-43 — Business & Corporate)
  getIranianStandardsCompliance: () => req<IranianStandardsReport>('/api/v1/accounting/iranian-standards'),
  evaluateInventoryLcnrv: () => req<InventoryLcnrvResult>('/api/v1/accounting/standards/lcnrv'),
  postInventoryLcnrv: (asOfDate?: string) =>
    req<InventoryLcnrvResult>('/api/v1/accounting/standards/lcnrv', {
      method: 'POST',
      body: JSON.stringify({ as_of_date: asOfDate || undefined }),
    }),
  runFxRevaluation: (entryDate?: string) =>
    req<FxRevaluationResult>('/api/v1/accounting/standards/fx-revalue', {
      method: 'POST',
      body: JSON.stringify({ entry_date: entryDate || undefined }),
    }),
  postSeveranceAccrual: (asOfDate?: string) =>
    req<SeveranceAccrualResult>('/api/v1/corporate/standards/severance', {
      method: 'POST',
      body: JSON.stringify({ as_of_date: asOfDate || undefined }),
    }),
  postTaxProvision: (body?: { from_date?: string; as_of_date?: string; tax_rate_percent?: number }) =>
    req<TaxProvisionResult>('/api/v1/corporate/standards/tax-provision', {
      method: 'POST',
      body: JSON.stringify(body ?? {}),
    }),
  listRevenueContracts: () => req<RevenueContract[]>('/api/v1/corporate/contracts'),
  createRevenueContract: (body: Record<string, unknown>) =>
    req<RevenueContract>('/api/v1/corporate/contracts', { method: 'POST', body: JSON.stringify(body) }),
  receiveContractAdvance: (id: string, body: { amount_irt: number; account_id: string; occurred_at?: string; notes?: string }) =>
    req<RevenueContract>(`/api/v1/corporate/contracts/${id}/advance`, { method: 'POST', body: JSON.stringify(body) }),
  satisfyContractObligation: (
    obligationId: string,
    body?: { progress_percent?: number; satisfied_date?: string; cost_center_id?: string; notes?: string }
  ) =>
    req<RevenueContract>(`/api/v1/corporate/contracts/obligations/${obligationId}/satisfy`, {
      method: 'POST',
      body: JSON.stringify(body ?? { progress_percent: 100 }),
    }),

  // v4.0.0 Complete Accounting Workbenches & Local AI Worker v5.0 Bridge
  autoReconcileBank: (body: {
    account_id: string;
    statement_ending_balance_irt?: number;
    fee_tolerance_irt?: number;
    date_window_days?: number;
    auto_mark_matched?: boolean;
    csv_text?: string;
  }) => req<AutoReconcileResult>('/api/v1/accounting/reconcile/auto', { method: 'POST', body: JSON.stringify(body) }),
  computeVatReturn: (body?: {
    from_date?: string;
    to_date?: string;
    exempt_sales_irt?: number;
    prior_credit_irt?: number;
    post_closing_voucher?: boolean;
  }) => req<VatReturnReport>('/api/v1/accounting/vat-return', { method: 'POST', body: JSON.stringify(body ?? {}) }),
  calculateCheckRasGiri: (body: {
    cheque_ids?: string[];
    items?: { label?: string; amount_irt: number; due_date: string }[];
    base_date?: string;
    monthly_discount_rate_pct?: number;
  }) => req<RasGiriResult>('/api/v1/cheques/rasgiri', { method: 'POST', body: JSON.stringify(body) }),
  getFreelanceArt131Tax: (jalaliYear?: number, exemptionIrt?: number) => {
    const qs = new URLSearchParams();
    if (jalaliYear) qs.set('jalali_year', String(jalaliYear));
    if (exemptionIrt !== undefined) qs.set('exemption_irt', String(exemptionIrt));
    const q = qs.toString();
    return req<FreelanceArt131TaxReport>(`/api/v1/freelance/tax-art131${q ? `?${q}` : ''}`);
  },
  calculateStd44LeaseSchedule: (body: {
    asset_title: string;
    monthly_payment_irt: number;
    term_months: number;
    annual_discount_rate_pct: number;
    start_date?: string;
  }) => req<LeaseScheduleReport>('/api/v1/corporate/standards/lease-schedule', { method: 'POST', body: JSON.stringify(body) }),
  testAssetImpairmentStd32: (body: {
    asset_id: string;
    fair_value_less_disposal_irt: number;
    value_in_use_irt: number;
    post_voucher?: boolean;
  }) => req<AssetImpairmentResult>('/api/v1/corporate/standards/impairment', { method: 'POST', body: JSON.stringify(body) }),
  getPersonalPortfolio: () => req<PersonalPortfolioReport>('/api/v1/personal/portfolio'),
  getLocalWorkerStatus: () =>
    req<{ online: boolean; endpoint: string; worker?: Record<string, unknown>; fallback?: string }>(
      '/api/v1/ai/local-worker/status'
    ),
  ingestWithLocalWorker: (text: string, batch_id?: string) =>
    req<{ source: string; data: unknown }>('/api/v1/ai/local-worker/ingest', {
      method: 'POST',
      body: JSON.stringify({ text, batch_id }),
    }),

  // v4.1.0 Pure-Algorithm Precision Endpoints
  getForensicAudit: () => req<ForensicAuditReport>('/api/v1/accounting/forensics'),
  validateIran: (value: string, kind: 'auto' | 'national_code' | 'legal_id' | 'card' | 'sheba' | 'sayad' = 'auto') =>
    req<IranValidationResult>('/api/v1/validate/iran', {
      method: 'POST',
      body: JSON.stringify({ kind, value }),
    }),
  evalMath: (expr: string) =>
    req<MathEvalResult>('/api/v1/math/eval', {
      method: 'POST',
      body: JSON.stringify({ expr }),
    }),
  calculateStatutoryBenefits: (body: StatutoryBenefitsInput) =>
    req<StatutoryBenefitsResult>('/api/v1/corporate/payroll/benefits-calc', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  listAutoRules: () => req<AutoRule[]>('/api/v1/rules'),
  upsertAutoRule: (body: UpsertAutoRuleInput) =>
    req<AutoRule>('/api/v1/rules', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  deleteAutoRule: (id: string) =>
    req<{ ok: boolean }>(`/api/v1/rules/${id}`, { method: 'DELETE' }),

  // v4.2.0 Institutional Quantitative Endpoints
  detectRecurringPatterns: () =>
    req<DetectedRecurringPattern[]>('/api/v1/analytics/recurring-patterns'),
  classifyTransactionSmart: (text: string, kind: 'expense' | 'income' = 'expense', amount_irt?: number) =>
    req<SmartClassifyResult>('/api/v1/nlp/classify', {
      method: 'POST',
      body: JSON.stringify({ text, kind, amount_irt }),
    }),
  calculateXirr: (events: { date: string; amount_irt: number }[]) =>
    req<XirrResult>('/api/v1/math/xirr', {
      method: 'POST',
      body: JSON.stringify({ events }),
    }),
  allocateExact: (total_irt: number, items: { label: string; weight: number }[]) =>
    req<{ total_irt: number; sum_check_irt: number; allocations: { label: string; share_pct: number; allocated_irt: number }[] }>(
      '/api/v1/math/allocate',
      { method: 'POST', body: JSON.stringify({ total_irt, items }) }
    ),
  optimizeDebts: (body: { monthly_budget_irt: number; default_annual_rate_pct?: number; debts?: Record<string, unknown>[] }) =>
    req<DebtOptimizeResult>('/api/v1/debts/optimize', {
      method: 'POST',
      body: JSON.stringify(body),
    }),
  getInventoryOptimization: (leadTimeDays = 7) =>
    req<InventoryOptimizationReport>(`/api/v1/business/inventory/optimization?lead_time_days=${leadTimeDays}`),
};
