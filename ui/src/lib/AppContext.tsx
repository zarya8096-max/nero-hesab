import React, { createContext, useCallback, useContext, useEffect, useState } from 'react';
import { api, getApiBase } from './api';
import type {
  Account,
  AgentProposal,
  AiProviderConfig,
  AppSettings,
  Category,
  Client,
  DomainEvent,
  ExchangeRate,
  FinancialOverview,
  PageId,
  Project,
} from './types';

export interface ToastItem {
  id: string;
  title: string;
  subtitle?: string;
  tone?: 'info' | 'success' | 'error' | 'agent';
}

interface AppContextValue {
  page: PageId;
  setPage: (p: PageId) => void;
  overview: FinancialOverview | null;
  accounts: Account[];
  categories: Category[];
  clients: Client[];
  projects: Project[];
  rates: ExchangeRate[];
  proposals: AgentProposal[];
  aiProviders: AiProviderConfig[];
  settings: AppSettings;
  serverOnline: boolean;
  sseConnected: boolean;
  loading: boolean;
  refreshTrigger: number;
  refreshAll: () => Promise<void>;
  updateSettings: (next: AppSettings) => Promise<void>;
  toggleTheme: () => void;
  quickAddOpen: boolean;
  setQuickAddOpen: (v: boolean) => void;
  quickAddDefaultKind: 'expense' | 'income' | 'transfer';
  openQuickAdd: (kind?: 'expense' | 'income' | 'transfer') => void;
  cmdOpen: boolean;
  setCmdOpen: (v: boolean) => void;
  aiDrawerOpen: boolean;
  setAiDrawerOpen: (v: boolean) => void;
  toasts: ToastItem[];
  pushToast: (title: string, subtitle?: string, tone?: ToastItem['tone']) => void;
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: 'dark',
  currency_display: 'IRT',
  persian_digits: true,
  freelancer_name: 'آرمان رضایی',
  freelancer_title: 'طراح محصول و توسعه‌دهنده فول‌استک',
  freelancer_phone: '0912-000-0000',
  freelancer_email: 'arman@nero.studio',
  default_payment_info: '',
  default_agent_policy: 'propose_only',
  default_agent_auto_limit_irt: 2000000,
  api_port: 4780,
};

const AppContext = createContext<AppContextValue | null>(null);

export const AppProvider: React.FC<{ children: React.ReactNode }> = ({ children }) => {
  const [page, setPage] = useState<PageId>('dashboard');
  const [overview, setOverview] = useState<FinancialOverview | null>(null);
  const [accounts, setAccounts] = useState<Account[]>([]);
  const [categories, setCategories] = useState<Category[]>([]);
  const [clients, setClients] = useState<Client[]>([]);
  const [projects, setProjects] = useState<Project[]>([]);
  const [rates, setRates] = useState<ExchangeRate[]>([]);
  const [proposals, setProposals] = useState<AgentProposal[]>([]);
  const [aiProviders, setAiProviders] = useState<AiProviderConfig[]>([]);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [serverOnline, setServerOnline] = useState(true);
  const [sseConnected, setSseConnected] = useState(false);
  const [loading, setLoading] = useState(true);
  const [refreshTrigger, setRefreshTrigger] = useState(0);

  const [quickAddOpen, setQuickAddOpen] = useState(false);
  const [quickAddDefaultKind, setQuickAddDefaultKind] = useState<'expense' | 'income' | 'transfer'>('expense');
  const [cmdOpen, setCmdOpen] = useState(false);
  const [aiDrawerOpen, setAiDrawerOpen] = useState(false);
  const [toasts, setToasts] = useState<ToastItem[]>([]);

  const pushToast = useCallback((title: string, subtitle?: string, tone: ToastItem['tone'] = 'info') => {
    const id = `${Date.now()}_${Math.random()}`;
    setToasts((prev) => [...prev.slice(-3), { id, title, subtitle, tone }]);
    setTimeout(() => {
      setToasts((prev) => prev.filter((t) => t.id !== id));
    }, 4500);
  }, []);

  const refreshAll = useCallback(async () => {
    try {
      const [ov, accs, cats, clis, prjs, rts, props, providers, sett] = await Promise.all([
        api.overview(),
        api.listAccounts(false),
        api.listCategories(),
        api.listClients(),
        api.listProjects(),
        api.listRates(),
        api.listProposals(),
        api.listAiProviders(),
        api.getSettings(),
      ]);
      setOverview(ov);
      setAccounts(accs);
      setCategories(cats);
      setClients(clis);
      setProjects(prjs);
      setRates(rts);
      setProposals(props);
      setAiProviders(providers);
      setSettings(sett);
      setServerOnline(true);
      setRefreshTrigger((n) => n + 1);
    } catch {
      setServerOnline(false);
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    refreshAll();
  }, [refreshAll]);

  // Apply theme to document
  useEffect(() => {
    let resolved = settings.theme;
    if (resolved === 'system') {
      resolved = window.matchMedia('(prefers-color-scheme: dark)').matches ? 'dark' : 'light';
    }
    document.documentElement.setAttribute('data-theme', resolved);
  }, [settings.theme]);

  // Real-time SSE sync from Rust backend (live updates when MCP / REST agents act!)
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
            data.event_type === 'proposal.created' ? `پیشنهاد جدید ایجنت (${data.actor})` : `بروزرسانی زنده (${data.actor})`,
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
      'workspace.reset',
    ];
    eventNames.forEach((name) => es.addEventListener(name, handleEvent));
    return () => {
      es.close();
    };
  }, [refreshAll, pushToast]);

  // Global keyboard shortcuts: Ctrl+K (Command Palette), Alt+N (Quick Add), Ctrl+J (AI Copilot Drawer)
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
        setQuickAddOpen(true);
      } else if (e.key === 'Escape') {
        setCmdOpen(false);
        setQuickAddOpen(false);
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

  const toggleTheme = useCallback(() => {
    const nextTheme: 'dark' | 'light' = settings.theme === 'light' ? 'dark' : 'light';
    updateSettings({ ...settings, theme: nextTheme });
  }, [settings, updateSettings]);

  const openQuickAdd = useCallback((kind: 'expense' | 'income' | 'transfer' = 'expense') => {
    setQuickAddDefaultKind(kind);
    setQuickAddOpen(true);
  }, []);

  return (
    <AppContext.Provider
      value={{
        page,
        setPage,
        overview,
        accounts,
        categories,
        clients,
        projects,
        rates,
        proposals,
        aiProviders,
        settings,
        serverOnline,
        sseConnected,
        loading,
        refreshTrigger,
        refreshAll,
        updateSettings,
        toggleTheme,
        quickAddOpen,
        setQuickAddOpen,
        quickAddDefaultKind,
        openQuickAdd,
        cmdOpen,
        setCmdOpen,
        aiDrawerOpen,
        setAiDrawerOpen,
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
