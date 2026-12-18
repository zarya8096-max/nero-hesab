import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';
import { api, getApiBase } from './api';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from './edition';
import type {
  Account,
  AgentProposal,
  AiProviderConfig,
  AppSettings,
  BusinessSummary,
  Category,
  Cheque,
  Client,
  CorporateSummary,
  CostCenter,
  DomainEvent,
  ExchangeRate,
  FinancialInsights,
  FinancialOverview,
  LedgerIntegrityReport,
  MonthCategoryComparison,
  PageId,
  Party,
  PersonalSummary,
  Product,
  Project,
  Transaction,
} from './types';

export interface QuickAddPreset {
  title?: string;
  categoryId?: string;
  amount?: number;
  accountId?: string;
}

export interface ToastItem {
  id: string;
  title: string;
  subtitle?: string;
  tone?: 'info' | 'success' | 'error' | 'agent';
}

export interface ActiveTimer {
  projectId: string;
  projectTitle: string;
  startedAt: number; // epoch ms
  elapsedSec: number;
}

interface AppContextValue {
  page: PageId;
  setPage: (p: PageId) => void;
  overview: FinancialOverview | null;
  insights: FinancialInsights | null;
  personalSummary: PersonalSummary | null;
  businessSummary: BusinessSummary | null;
  corporateSummary: CorporateSummary | null;
  costCenters: CostCenter[];
  ledgerIntegrity: LedgerIntegrityReport | null;
  monthComparison: MonthCategoryComparison[];
  cheques: Cheque[];
  isPersonalMode: boolean;
  isBusinessMode: boolean;
  isCorporateMode: boolean;
  accounts: Account[];
  categories: Category[];
  clients: Client[];
  projects: Project[];
  products: Product[];
  parties: Party[];
  rates: ExchangeRate[];
  proposals: AgentProposal[];
  aiProviders: AiProviderConfig[];
  stagedImportCount: number;
  settings: AppSettings;
  serverOnline: boolean;
  sseConnected: boolean;
  loading: boolean;
  refreshTrigger: number;
  refreshAll: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<void>;
  switchWorkspaceMode: (mode: 'personal' | 'freelance') => Promise<void>;
  toggleTheme: () => void;
  privacyMode: boolean;
  togglePrivacyMode: () => void;
  quickAddOpen: boolean;
  setQuickAddOpen: (v: boolean) => void;
  quickAddDefaultKind: 'expense' | 'income' | 'transfer';
  quickAddPreset: QuickAddPreset | null;
  openQuickAdd: (kind?: 'expense' | 'income' | 'transfer', preset?: QuickAddPreset) => void;
  onboardingOpen: boolean;
  setOnboardingOpen: (v: boolean) => void;
  splitModalOpen: boolean;
  setSplitModalOpen: (v: boolean) => void;
  smsModalOpen: boolean;
  setSmsModalOpen: (v: boolean) => void;
  editingTx: Transaction | null;
  setEditingTx: (tx: Transaction | null) => void;
  cmdOpen: boolean;
  setCmdOpen: (v: boolean) => void;
  aiDrawerOpen: boolean;
  setAiDrawerOpen: (v: boolean) => void;
  activeTimer: ActiveTimer | null;
  startProjectTimer: (project: Project) => void;
  stopProjectTimer: () => Promise<void>;
  toasts: ToastItem[];
  pushToast: (title: string, subtitle?: string, tone?: ToastItem['tone']) => void;
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: 'dark',
  currency_display: 'IRT',
  persian_digits: true,
  workspace_mode: APP_META.edition,
  show_developer_hub: !IS_PERSONAL_APP,
  onboarding_completed: true,
  monthly_spending_goal_irt: 0,
  freelancer_name: IS_PERSONAL_APP
    ? 'کاربر نِرو شخصی'
    : IS_BUSINESS_APP
    ? 'فروشگاه دیجیتال نِرو'
    : IS_CORPORATE_APP
    ? 'شرکت پارس‌داده نِرو'
    : 'آرمان رضایی',
  freelancer_title: IS_PERSONAL_APP
    ? 'مدیریت مالی شخصی و خانواده'
    : IS_BUSINESS_APP
    ? 'حسابداری فروشگاه و کسب‌وکار'
    : IS_CORPORATE_APP
    ? 'سامانه جامع حسابداری شرکتی'
    : 'طراح محصول و توسعه‌دهنده فول‌استک',
  freelancer_phone: '0912-000-0000',
  freelancer_email: 'user@nero.studio',
  default_payment_info: '',
  default_agent_policy: 'propose_only',
  default_agent_auto_limit_irt: 2000000,
  api_port: APP_META.defaultPort,
  fiscal_lock_date: null,
  default_vat_percent: 10,
  business_name: 'فروشگاه و کسب‌وکار نِرو',
  business_national_id: '',
  business_economic_code: '',
  business_address: '',
};

const AppContext = createContext<AppContextValue | null>(null);

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [page, setPage] = useState<PageId>('dashboard');
  const [overview, setOverview] = useState<FinancialOverview | null>(null);
  const [insights, setInsights] = useState<FinancialInsights | null>(null);
  const [personalSummary, setPersonalSummary] = useState<PersonalSummary | null>(null);
  const [businessSummary, setBusinessSummary] = useState<BusinessSummary | null>(null);
  const [corporateSummary, setCorporateSummary] = useState<CorporateSummary | null>(null);
  const [costCenters, setCostCenters] = useState<CostCenter[]>([]);
  const [ledgerIntegrity, setLedgerIntegrity] = useState<LedgerIntegrityReport | null>(null);
  const [products, setProducts] = useState<Product[]>([]);
  const [parties, setParties] = useState<Party[]>([]);
  const [monthComparison, setMonthComparison] = useState<MonthCategoryComparison[]>([]);
  const [cheques, setCheques] = useState<Cheque[]>([]);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [rates, setRates] = useState<ExchangeRate[]>([]);
  const [proposals, setProposals] = useState<AgentProposal[]>([]);
  const [aiProviders, setAiProviders] = useState<AiProviderConfig[]>([]);
  const [stagedImportCount, setStagedImportCount] = useState(0);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [serverOnline, setServerOnline] = useState(true);
  const [sseConnected, setSseConnected] = useState(false);
  const [loading, setLoading] = useState(true);
  const [refreshTrigger, setRefreshTrigger] = useState(0);

  const [privacyMode, setPrivacyMode] = useState(false);
  const [quickAddOpen, setQuickAddOpen] = useState(false);
  const [quickAddDefaultKind, setQuickAddDefaultKind] = useState<'expense' | 'income' | 'transfer'>('expense');
  const [quickAddPreset, setQuickAddPreset] = useState<QuickAddPreset | null>(null);
  const [onboardingOpen, setOnboardingOpen] = useState(false);
  const [splitModalOpen, setSplitModalOpen] = useState(false);
  const [smsModalOpen, setSmsModalOpen] = useState(false);
  const [editingTx, setEditingTx] = useState<Transaction | null>(null);
  const [cmdOpen, setCmdOpen] = useState(false);
  const [aiDrawerOpen, setAiDrawerOpen] = useState(false);
  const [activeTimer, setActiveTimer] = useState<ActiveTimer | null>(null);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const pushToast = useCallback((title: string, subtitle?: string, tone: ToastItem['tone'] = 'info') => {
    const id = `${Date.now()}_${Math.random()}`;
    setToasts((prev) => [...prev.slice(-3), { id, title, subtitle, tone }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  // Single blazing-fast /api/v1/bootstrap call with automatic startup retry for rock-solid Windows boot!
  const refreshAll = useCallback(async () => {
    const maxAttempts = loading ? 10 : 1;
    for (let attempt = 1; attempt <= maxAttempts; attempt++) {
      try {
        const data = await api.bootstrap();
        setOverview(data.overview);
        setInsights(data.insights);
        setPersonalSummary(data.personal_summary);
        setBusinessSummary(data.business_summary ?? null);
        setCorporateSummary(data.corporate_summary ?? null);
        setCostCenters(data.cost_centers ?? []);
        setLedgerIntegrity(data.ledger_integrity ?? null);
        setMonthComparison(data.month_comparison ?? []);
        setCheques(data.cheques ?? []);
        setAccounts(data.accounts);
        setCategories(data.categories);
        setClients(data.clients);
        setProjects(data.projects);
        setProducts(data.products ?? []);
        setParties(data.parties ?? []);
        setRates(data.rates);
        setProposals(data.proposals);
        setAiProviders(data.ai_providers);
        setStagedImportCount(data.staged_import_count ?? 0);
        setSettings(data.settings);
        setServerOnline(true);
        setRefreshTrigger((n) => n + 1);
        setLoading(false);
        return;
      } catch {
        if (attempt < maxAttempts) {
          await new Promise((r) => setTimeout(r, 350));
        } else {
          setServerOnline(false);
          setLoading(false);
        }
      }
    }
  }, [loading]);

  useEffect(() => {
    refreshAll();
  }, [refreshAll]);

  // Apply edition, theme & privacy mode to document root
  useEffect(() => {
    document.documentElement.setAttribute('data-edition', APP_META.edition);
  }, []);

  useEffect(() => {
    let resolved = settings.theme;
    if (resolved === 'system') {
      resolved = window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    }
    document.documentElement.setAttribute('data-theme', resolved);
  }, [settings.theme]);

  useEffect(() => {
    document.documentElement.setAttribute('data-privacy', privacyMode ? 'true' : 'false');
  }, [privacyMode]);

  // Tick active freelance timer every second
  useEffect(() => {
    if (!activeTimer) return;
    const interval = setInterval(() => {
      setActiveTimer((prev) =>
        prev ? { ...prev, elapsedSec: Math.max(0, Math.floor((Date.now() - prev.startedAt) / 1000)) } : null
      );
    }, 1000);
    return () => clearInterval(interval);
  }, [activeTimer?.projectId, activeTimer?.startedAt]);

  const startProjectTimer = useCallback(
    (project: Project) => {
      setActiveTimer({
        projectId: project.id,
        projectTitle: project.title,
        startedAt: Date.now(),
        elapsedSec: 0,
      });
      pushToast('تایمر پروژه شروع شد', project.title, 'info');
    },
    [pushToast]
  );

  const stopProjectTimer = useCallback(async () => {
    if (!activeTimer) return;
    const addedHours = Math.max(0.1, Math.round((activeTimer.elapsedSec / 3600) * 100) / 100);
    const proj = projects.find((p) => p.id === activeTimer.projectId);
    setActiveTimer(null);
    if (proj) {
      const nextHours = Math.round((proj.logged_hours + addedHours) * 100) / 100;
      await api.updateProject(proj.id, { logged_hours: nextHours });
      pushToast('زمان کار ثبت شد', `+${addedHours} ساعت به پروژه «${proj.title}» اضافه شد`, 'success');
      await refreshAll();
    }
  }, [activeTimer, projects, pushToast, refreshAll]);

  // Real-time SSE sync from Rust backend
  useEffect(() => {
    const es = new EventSource(`${getApiBase()}/api/v1/events`);
    es.onopen = () => setSseConnected(true);
    es.onerror = () => setSseConnected(false);

    const handleEvent = (ev: MessageEvent) => {
      try {
        const data: DomainEvent = JSON.parse(ev.data);
        const isAgent = data.actor && data.actor !== 'کاربر';
        if (isAgent || data.event_type === 'proposal.created') {
          pushToast(
            data.event_type === 'proposal.created'
              ? `پیشنهاد جدید ایجنت (${data.actor})`
              : `بروزرسانی زنده (${data.actor})`,
            data.summary_fa,
            'agent'
          );
        }
        refreshAll();
      } catch {
        refreshAll();
      }
    };

    const eventNames = [
      'transaction.created',
      'transaction.updated',
      'transaction.transfer',
      'transaction.deleted',
      'account.created',
      'account.updated',
      'account.deleted',
      'project.created',
      'project.updated',
      'invoice.created',
      'invoice.paid',
      'proposal.created',
      'proposal.approved',
      'proposal.rejected',
      'budget.updated',
      'debt.created',
      'debt.paid',
      'goal.created',
      'goal.updated',
      'cheque.created',
      'cheque.cleared',
      'milestone.paid',
      'import.committed',
      'workspace.reset',
      'journal.created',
      'reconcile.completed',
      'fiscal.lock_updated',
      'product.created',
      'product.updated',
      'product.deleted',
      'stock.adjusted',
      'party.created',
      'party.deleted',
      'party.settled',
      'business_invoice.created',
      'business_invoice.paid',
      'cost_center.created',
      'cost_center.deleted',
      'employee.created',
      'employee.updated',
      'employee.deleted',
      'payroll.created',
      'payroll.paid',
      'asset.created',
      'asset.updated',
      'asset.depreciated',
      'petty_cash.updated',
      'petty_cash.approved',
      'shareholder.created',
      'shareholder.deleted',
      'fiscal.closed',
      'contract.updated',
    ];
    eventNames.forEach((name) => es.addEventListener(name, handleEvent));
    return () => {
      es.close();
    };
  }, [refreshAll, pushToast]);

  // Global keyboard shortcuts: Ctrl+K, Ctrl+J, Alt+N, Alt+P (Privacy Blur), Alt+S (SMS Bulk Import)
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setCmdOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'j') {
        e.preventDefault();
        setAiDrawerOpen((v) => !v);
      } else if (e.altKey && e.key.toLowerCase() === 'n') {
        e.preventDefault();
        setQuickAddDefaultKind('expense');
        setQuickAddPreset(null);
        setQuickAddOpen(true);
      } else if (e.altKey && e.key.toLowerCase() === 'p') {
        e.preventDefault();
        setPrivacyMode((v) => !v);
      } else if (e.altKey && e.key.toLowerCase() === 's') {
        e.preventDefault();
        setSmsModalOpen(true);
      } else if (e.key === 'Escape') {
        setCmdOpen(false);
        setQuickAddOpen(false);
        setSmsModalOpen(false);
        setEditingTx(null);
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, []);

  const updateSettings = useCallback(async (next: AppSettings) => {
    setSettings(next);
    const saved = await api.saveSettings(next);
    setSettings(saved);
  }, []);

  const switchWorkspaceMode = useCallback(
    async (mode: 'personal' | 'freelance') => {
      const next: AppSettings = {
        ...settings,
        workspace_mode: mode,
        show_developer_hub: mode === 'freelance' ? true : settings.show_developer_hub,
        onboarding_completed: true,
      };
      await updateSettings(next);
      if (mode === 'personal' && page === 'freelance') {
        setPage('dashboard');
      }
      pushToast(
        mode === 'personal' ? 'حالت شخصی و روزمره فعال شد' : 'حالت فریلنسری و پروژه‌ای فعال شد',
        mode === 'personal'
          ? 'رابط کاربری ساده و مخصوص مدیریت خرج و دخل روزمره شد'
          : 'استودیو پروژه‌ها، کارفرمایان و فاکتورها در دسترس است',
        'success'
      );
      await refreshAll();
    },
    [settings, page, updateSettings, pushToast, refreshAll]
  );

  const toggleTheme = useCallback(() => {
    const nextTheme: 'dark' | 'light' = settings.theme === 'light' ? 'dark' : 'light';
    updateSettings({ ...settings, theme: nextTheme });
  }, [settings, updateSettings]);

  const togglePrivacyMode = useCallback(() => {
    setPrivacyMode((v) => !v);
  }, []);

  const openQuickAdd = useCallback((kind: 'expense' | 'income' | 'transfer' = 'expense', preset?: QuickAddPreset) => {
    setQuickAddDefaultKind(kind);
    setQuickAddPreset(preset ?? null);
    setQuickAddOpen(true);
  }, []);

  const isPersonalMode = IS_PERSONAL_APP;
  const isBusinessMode = IS_BUSINESS_APP;
  const isCorporateMode = IS_CORPORATE_APP;

  return (
    <AppContext.Provider
      value={{
        page,
        setPage,
        overview,
        insights,
        personalSummary,
        businessSummary,
        corporateSummary,
        costCenters,
        ledgerIntegrity,
        monthComparison,
        cheques,
        isPersonalMode,
        isBusinessMode,
        isCorporateMode,
        accounts,
        categories,
        clients,
        projects,
        products,
        parties,
        rates,
        proposals,
        aiProviders,
        stagedImportCount,
        settings,
        serverOnline,
        sseConnected,
        loading,
        refreshTrigger,
        refreshAll,
        updateSettings,
        switchWorkspaceMode,
        toggleTheme,
        privacyMode,
        togglePrivacyMode,
        quickAddOpen,
        setQuickAddOpen,
        quickAddDefaultKind,
        quickAddPreset,
        openQuickAdd,
        onboardingOpen,
        setOnboardingOpen,
        splitModalOpen,
        setSplitModalOpen,
        smsModalOpen,
        setSmsModalOpen,
        editingTx,
        setEditingTx,
        cmdOpen,
        setCmdOpen,
        aiDrawerOpen,
        setAiDrawerOpen,
        activeTimer,
        startProjectTimer,
        stopProjectTimer,
        toasts,
        pushToast,
      }}
    >
      {children}
    </AppContext.Provider>
  );
};

export function useApp() {
  const ctx = useContext(AppContext);
  if (!ctx) throw new Error('useApp must be used inside AppProvider');
  return ctx;
}
