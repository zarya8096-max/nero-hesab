import React from 'react';
import {
  ArrowLeftRight,
  BarChart3,
  Bot,
  Briefcase,
  Cpu,
  CreditCard,
  FolderInput,
  Home,
  LayoutDashboard,
  PieChart,
  ReceiptText,
  Settings,
  ShieldCheck,
  Sparkles,
} from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { fmtDigits } from '../lib/format';
import type { PageId } from '../lib/types';

interface NavGroup {
  label: string;
  items: { id: PageId; label: string; icon: React.FC<{ className?: string }>; badge?: number; aiAccent?: boolean }[];
}

export const Sidebar: React.FC<{ collapsed: boolean }> = ({ collapsed }) => {
  const {
    page,
    setPage,
    proposals,
    stagedImportCount,
    settings,
    isPersonalMode,
    switchWorkspaceMode,
    serverOnline,
    sseConnected,
  } = useApp();
  const pendingCount = proposals.filter((p) => p.status === 'pending').length;
  const showDevHub = !isPersonalMode || settings.show_developer_hub || pendingCount > 0;

  const groups: NavGroup[] = isPersonalMode
    ? [
        {
          label: 'مالی روزمره',
          items: [
            { id: 'dashboard', label: 'خانه و داشبورد', icon: Home },
            { id: 'transactions', label: 'خرج و دخل من', icon: ArrowLeftRight },
            { id: 'import', label: 'عکس رسید و پیامک', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
            { id: 'accounts', label: 'کارت‌ها و کیف‌پول', icon: CreditCard },
          ],
        },
        {
          label: 'برنامه‌ریزی و اهداف',
          items: [
            { id: 'budgets', label: 'بودجه و پس‌انداز', icon: PieChart },
            { id: 'debts', label: 'قسط، وام و قبوض', icon: ReceiptText },
            { id: 'reports', label: 'گزارش ماهانه', icon: BarChart3 },
          ],
        },
        {
          label: 'دستیار هوشمند',
          items: [
            { id: 'copilot', label: 'دستیار مالی من', icon: Sparkles, aiAccent: true },
            ...(showDevHub
              ? [{ id: 'agents' as PageId, label: 'مرکز ایجنت و MCP', icon: Bot, badge: pendingCount, aiAccent: true }]
              : []),
          ],
        },
      ]
    : [
        {
          label: 'مالی روزمره',
          items: [
            { id: 'dashboard', label: 'داشبورد', icon: LayoutDashboard },
            { id: 'transactions', label: 'تراکنش‌ها و دفتر', icon: ArrowLeftRight },
            { id: 'import', label: 'ورود انبوه و مرتب‌سازی', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
            { id: 'accounts', label: 'حساب‌ها و کارت‌ها', icon: CreditCard },
          ],
        },
        {
          label: 'فریلنسری و برنامه‌ریزی',
          items: [
            { id: 'freelance', label: 'استودیو فریلنسری', icon: Briefcase },
            { id: 'budgets', label: 'بودجه و اهداف', icon: PieChart },
            { id: 'debts', label: 'بدهی، وام و اشتراک‌ها', icon: ReceiptText },
            { id: 'reports', label: 'گزارش و تحلیل', icon: BarChart3 },
          ],
        },
        {
          label: 'هوش مصنوعی و ایجنت‌ها',
          items: [
            { id: 'copilot', label: 'دستیار هوشمند', icon: Sparkles, aiAccent: true },
            { id: 'agents', label: 'مرکز ایجنت و MCP', icon: Bot, badge: pendingCount, aiAccent: true },
          ],
        },
      ];

  return (
    <aside
      style={{
        background: 'var(--bg-sidebar)',
        borderLeft: '1px solid var(--border-subtle)',
      }}
      className={`no-print flex h-full shrink-0 flex-col transition-all duration-200 ${collapsed ? 'w-[76px]' : 'w-[258px]'}`}
    >
      {/* Brand Header */}
      <div className="flex items-center gap-3 px-4 pt-5 pb-4">
        <div
          className={`flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-white shadow-lg ${
            isPersonalMode
              ? 'bg-gradient-to-br from-emerald-500 to-teal-600 shadow-emerald-500/25'
              : 'ai-gradient shadow-indigo-500/25'
          }`}
        >
          <Cpu className="h-5 w-5" />
        </div>
        {!collapsed && (
          <div className="min-w-0">
            <div className="flex items-center gap-2">
              <span className="text-base font-extrabold tracking-tight">نِرو حساب</span>
              <span
                className={`rounded-md px-1.5 py-0.5 text-[10px] font-bold ${
                  isPersonalMode ? 'bg-emerald-500/15 text-emerald-400' : 'bg-indigo-500/15 text-indigo-400'
                }`}
              >
                {isPersonalMode ? 'نسخه شخصی' : 'AI-Native'}
              </span>
            </div>
            <div className="truncate text-[11px] text-[var(--text-muted)]">
              {isPersonalMode ? 'مدیریت مالی روزمره و هوشمند' : 'حسابداری هوشمند فریلنسری'}
            </div>
          </div>
        )}
      </div>

      {/* Navigation Groups */}
      <nav className="flex-1 space-y-5 overflow-y-auto px-3 py-2">
        {groups.map((g) => (
          <div key={g.label}>
            {!collapsed && (
              <div className="mb-2 px-3 text-[11px] font-semibold tracking-wide text-[var(--text-muted)]">
                {g.label}
              </div>
            )}
            <div className="space-y-1">
              {g.items.map((item) => {
                const Icon = item.icon;
                const active = page === item.id;
                return (
                  <button
                    key={item.id}
                    onClick={() => setPage(item.id)}
                    title={collapsed ? item.label : undefined}
                    className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition-all cursor-pointer ${
                      active
                        ? item.aiAccent
                          ? 'bg-gradient-to-l from-indigo-500/20 via-violet-500/15 to-transparent text-indigo-400 font-semibold border border-indigo-500/25'
                          : isPersonalMode
                          ? 'bg-emerald-500/12 text-emerald-400 font-semibold border border-emerald-500/25'
                          : 'bg-[var(--bg-surface-2)] text-[var(--text-primary)] font-semibold border border-[var(--border-strong)]'
                        : 'text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)]/70 hover:text-[var(--text-primary)] border border-transparent'
                    }`}
                  >
                    <Icon
                      className={`h-[18px] w-[18px] shrink-0 transition ${
                        active
                          ? item.aiAccent
                            ? 'text-indigo-400'
                            : isPersonalMode
                            ? 'text-emerald-400'
                            : 'text-indigo-400'
                          : 'text-[var(--text-muted)] group-hover:text-[var(--text-primary)]'
                      }`}
                    />
                    {!collapsed && <span className="flex-1 truncate text-right">{item.label}</span>}
                    {item.badge && item.badge > 0 ? (
                      <span className="tnum flex h-5 min-w-5 items-center justify-center rounded-full bg-indigo-500 px-1.5 text-[11px] font-bold text-white shadow-sm shadow-indigo-500/50">
                        {fmtDigits(item.badge, settings.persian_digits)}
                      </span>
                    ) : null}
                  </button>
                );
              })}
            </div>
          </div>
        ))}
      </nav>

      {/* Bottom 1-Click Mode Switcher + Settings + Status Pill */}
      <div className="space-y-2 border-t border-[var(--border-subtle)] p-3">
        {!collapsed && (
          <div className="grid grid-cols-2 gap-1 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] p-1">
            <button
              onClick={() => !isPersonalMode && switchWorkspaceMode('personal')}
              className={`flex items-center justify-center gap-1 rounded-lg py-1.5 text-[11px] font-bold transition cursor-pointer ${
                isPersonalMode
                  ? 'bg-emerald-500 text-white shadow-sm shadow-emerald-500/30'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              <Home className="h-3.5 w-3.5" />
              شخصی
            </button>
            <button
              onClick={() => isPersonalMode && switchWorkspaceMode('freelance')}
              className={`flex items-center justify-center gap-1 rounded-lg py-1.5 text-[11px] font-bold transition cursor-pointer ${
                !isPersonalMode
                  ? 'bg-indigo-500 text-white shadow-sm shadow-indigo-500/30'
                  : 'text-[var(--text-muted)] hover:text-[var(--text-primary)]'
              }`}
            >
              <Briefcase className="h-3.5 w-3.5" />
              فریلنسری
            </button>
          </div>
        )}

        <button
          onClick={() => setPage('settings')}
          className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition cursor-pointer ${
            page === 'settings'
              ? 'bg-[var(--bg-surface-2)] text-[var(--text-primary)] font-semibold border border-[var(--border-strong)]'
              : 'text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)]/70 hover:text-[var(--text-primary)] border border-transparent'
          }`}
        >
          <Settings className="h-[18px] w-[18px] shrink-0 text-[var(--text-muted)]" />
          {!collapsed && <span>تنظیمات و پشتیبان</span>}
        </button>

        {!collapsed &&
          (showDevHub ? (
            <button
              onClick={() => setPage('agents')}
              className="flex w-full items-center justify-between rounded-xl bg-[var(--bg-surface-2)] px-3 py-2 text-[11px] transition hover:border-[var(--border-strong)] border border-[var(--border-subtle)] cursor-pointer"
            >
              <div className="flex items-center gap-2">
                <span
                  className={`h-2 w-2 rounded-full ${
                    serverOnline ? (sseConnected ? 'bg-emerald-400 animate-pulse' : 'bg-emerald-400') : 'bg-rose-500'
                  }`}
                />
                <span className="font-medium text-[var(--text-secondary)]">
                  {serverOnline ? 'API و MCP متصل' : 'سرور قطع است'}
                </span>
              </div>
              <span className="tnum font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">
                :{settings.api_port}
              </span>
            </button>
          ) : (
            <div className="flex w-full items-center justify-between rounded-xl bg-[var(--bg-surface-2)]/60 px-3 py-2 text-[11px] border border-[var(--border-subtle)]">
              <div className="flex items-center gap-2">
                <ShieldCheck className={`h-3.5 w-3.5 ${serverOnline ? 'text-emerald-400' : 'text-rose-400'}`} />
                <span className="font-medium text-[var(--text-secondary)]">
                  {serverOnline ? 'دیتابیس محلی و امن' : 'سرور قطع است'}
                </span>
              </div>
              <span className={`h-2 w-2 rounded-full ${serverOnline ? 'bg-emerald-400' : 'bg-rose-500'}`} />
            </div>
          ))}
      </div>
    </aside>
  );
};
