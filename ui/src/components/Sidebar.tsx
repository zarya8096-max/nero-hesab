import React from 'react';
import {
  ArrowLeftRight,
  BarChart3,
  Bot,
  Briefcase,
  Building2,
  Cpu,
  CreditCard,
  FolderInput,
  Home,
  Landmark,
  LayoutDashboard,
  Package,
  PieChart,
  ReceiptText,
  Scale,
  Settings,
  ShieldCheck,
  ShoppingCart,
  Sparkles,
  Store,
  Users,
  Wallet,
  X,
} from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { fmtDigits } from '../lib/format';
import type { PageId } from '../lib/types';

interface NavGroup {
  label: string;
  items: { id: PageId; label: string; icon: React.FC<{ className?: string; style?: React.CSSProperties }>; badge?: number; aiAccent?: boolean }[];
}

export const Sidebar: React.FC<{
  collapsed: boolean;
  mobileOpen?: boolean;
  onCloseMobile?: () => void;
}> = ({ collapsed, mobileOpen = false, onCloseMobile }) => {
  const {
    page,
    setPage,
    proposals,
    stagedImportCount,
    businessSummary,
    corporateSummary,
    settings,
    serverOnline,
    sseConnected,
  } = useApp();
  const pendingCount = proposals.filter((p) => p.status === 'pending').length;
  const lowStockBadge = businessSummary?.low_stock_count ?? 0;
  const pettyBadge = corporateSummary?.pending_petty_vouchers_count ?? 0;

  const groups: NavGroup[] = IS_PERSONAL_APP
    ? [
        {
          label: 'مالی روزمره',
          items: [
            { id: 'dashboard', label: 'خانه و نمای امروز', icon: Home },
            { id: 'transactions', label: 'خرج و دخل من', icon: ArrowLeftRight },
            { id: 'import', label: 'عکس رسید و پیامک', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
            { id: 'accounts', label: 'کارت‌ها، طلا و کیف‌پول', icon: CreditCard },
          ],
        },
        {
          label: 'برنامه‌ریزی و دقت مالی',
          items: [
            { id: 'budgets', label: 'بودجه و پس‌انداز', icon: PieChart },
            { id: 'debts', label: 'چک، قسط، وام و دُنگ', icon: ReceiptText },
            { id: 'accounting', label: 'تطبیق کارت و دارایی خالص', icon: Scale },
            { id: 'reports', label: 'گزارش ماهانه', icon: BarChart3 },
          ],
        },
        {
          label: 'هوش مصنوعی و MCP محلی',
          items: [
            { id: 'copilot', label: 'دستیار مالی من', icon: Sparkles, aiAccent: true },
            { id: 'agents', label: 'اتصال ایجنت (MCP محلی)', icon: Bot, badge: pendingCount, aiAccent: true },
          ],
        },
      ]
    : IS_BUSINESS_APP
    ? [
        {
          label: 'فروشگاه و انبار (ERP)',
          items: [
            { id: 'dashboard', label: 'داشبورد فروشگاه', icon: Store },
            { id: 'pos', label: 'صندوق فروش سریع (POS)', icon: ShoppingCart },
            { id: 'inventory', label: 'انبار، کالاها و کاردکس', icon: Package, badge: lowStockBadge },
            { id: 'parties', label: 'فاکتورها و اشخاص', icon: Users },
          ],
        },
        {
          label: 'حسابداری حرفه‌ای دوطرفه',
          items: [
            { id: 'accounting', label: 'دفتر کل، تراز و P&L', icon: Scale },
            { id: 'accounts', label: 'کارتخوان، صندوق و بانک', icon: CreditCard },
            { id: 'transactions', label: 'تراکنش‌ها و هزینه‌ها', icon: ArrowLeftRight },
            { id: 'debts', label: 'چک صیادی و تعهدات', icon: ReceiptText },
            { id: 'reports', label: 'گزارش و شبیه‌ساز', icon: BarChart3 },
            { id: 'import', label: 'ورود انبوه اسناد', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
          ],
        },
        {
          label: 'هوش مصنوعی و MCP محلی',
          items: [
            { id: 'copilot', label: 'دستیار مدیر مالی', icon: Sparkles, aiAccent: true },
            { id: 'agents', label: 'اتصال ایجنت (MCP محلی)', icon: Bot, badge: pendingCount, aiAccent: true },
          ],
        },
      ]
    : IS_CORPORATE_APP
    ? [
        {
          label: 'مدیریت شرکتی (ERP)',
          items: [
            { id: 'dashboard', label: 'داشبورد مدیر مالی', icon: Building2 },
            { id: 'payroll', label: 'حقوق، پرسنل و مراکز هزینه', icon: Users },
            { id: 'assets_petty', label: 'اموال، استهلاک و تنخواه', icon: Wallet, badge: pettyBadge },
            { id: 'parties', label: 'فاکتور رسمی B2B و اشخاص', icon: ReceiptText },
            { id: 'governance', label: 'استاندارد ۴۳، فصلی و بستن سال', icon: Landmark },
          ],
        },
        {
          label: 'حسابداری رسمی دوطرفه',
          items: [
            { id: 'accounting', label: 'دفتر کل، تراز، P&L و ترازنامه', icon: Scale },
            { id: 'accounts', label: 'حساب‌های حقوقی و خزانه', icon: CreditCard },
            { id: 'transactions', label: 'تراکنش‌ها و هزینه‌ها', icon: ArrowLeftRight },
            { id: 'debts', label: 'چک صیادی و تعهدات', icon: PieChart },
            { id: 'reports', label: 'گزارش ۶ ماهه و پیش‌بینی', icon: BarChart3 },
            { id: 'import', label: 'ورود انبوه اسناد بانکی', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
          ],
        },
        {
          label: 'هوش مصنوعی و MCP محلی',
          items: [
            { id: 'copilot', label: 'دستیار CFO هوشمند', icon: Sparkles, aiAccent: true },
            { id: 'agents', label: 'اتصال ایجنت (MCP محلی)', icon: Bot, badge: pendingCount, aiAccent: true },
          ],
        },
      ]
    : [
        {
          label: 'حسابداری و جریان نقدی',
          items: [
            { id: 'dashboard', label: 'داشبورد فریلنس', icon: LayoutDashboard },
            { id: 'transactions', label: 'تراکنش‌ها و دفتر', icon: ArrowLeftRight },
            { id: 'import', label: 'ورود انبوه و مرتب‌سازی', icon: FolderInput, badge: stagedImportCount, aiAccent: true },
            { id: 'accounts', label: 'حساب‌ها، ارز و طلا', icon: CreditCard },
          ],
        },
        {
          label: 'پروژه و حسابداری دوطرفه',
          items: [
            { id: 'freelance', label: 'پروژه، فاز و فاکتور', icon: Briefcase },
            { id: 'accounting', label: 'دفتر کل، تراز و P&L', icon: Scale },
            { id: 'budgets', label: 'بودجه و اهداف', icon: PieChart },
            { id: 'debts', label: 'چک، بدهی و اشتراک', icon: ReceiptText },
            { id: 'reports', label: 'گزارش و پیش‌بینی', icon: BarChart3 },
          ],
        },
        {
          label: 'هوش مصنوعی و MCP محلی',
          items: [
            { id: 'copilot', label: 'دستیار هوشمند', icon: Sparkles, aiAccent: true },
            { id: 'agents', label: 'اتصال ایجنت (MCP محلی)', icon: Bot, badge: pendingCount, aiAccent: true },
          ],
        },
      ];

  const port = settings.api_port || APP_META.defaultPort;

  const navigateTo = (id: PageId) => {
    setPage(id);
    onCloseMobile?.();
  };

  const renderAsideBody = (isMobileDrawer: boolean) => {
    const isNarrow = !isMobileDrawer && collapsed;
    return (
      <>
        {/* Dedicated Standalone App Brand Header */}
        <div className="flex items-center justify-between gap-3 px-4 pt-5 pb-4 safe-top border-b border-[var(--border-subtle)] mb-2">
          <div className="flex items-center gap-3 min-w-0">
            <div
              className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-white"
              style={{ background: 'var(--accent-primary)' }}
            >
              {IS_PERSONAL_APP ? (
                <Home className="h-5 w-5" />
              ) : IS_BUSINESS_APP ? (
                <Store className="h-5 w-5" />
              ) : IS_CORPORATE_APP ? (
                <Building2 className="h-5 w-5" />
              ) : (
                <Cpu className="h-5 w-5" />
              )}
            </div>
            {!isNarrow && (
              <div className="min-w-0">
                <div className="flex items-center gap-2">
                  <span className="text-sm font-extrabold tracking-tight">{APP_META.nameFa}</span>
                  <span className="edition-pill rounded-md px-1.5 py-0.5 text-[10px] font-bold">
                    {APP_META.version}
                  </span>
                </div>
                <div className="truncate text-[11px] text-[var(--text-muted)]">{APP_META.taglineFa}</div>
              </div>
            )}
          </div>
          {isMobileDrawer && (
            <button
              onClick={onCloseMobile}
              className="flex h-8 w-8 items-center justify-center rounded-lg border border-[var(--border-subtle)] text-[var(--text-secondary)] cursor-pointer"
              aria-label="بستن منو"
            >
              <X className="h-4 w-4" />
            </button>
          )}
        </div>

        {/* Navigation Groups */}
        <nav className="flex-1 space-y-5 overflow-y-auto px-3 py-2">
          {groups.map((g) => (
            <div key={g.label}>
              {!isNarrow && (
                <div className="mb-1.5 px-3 text-[11px] font-semibold tracking-wide text-[var(--text-muted)]">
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
                      onClick={() => navigateTo(item.id)}
                      title={isNarrow ? item.label : undefined}
                      style={
                        active
                          ? {
                              background: 'var(--accent-soft)',
                              color: 'var(--accent-hover)',
                              borderColor: 'var(--accent-border)',
                            }
                          : undefined
                      }
                      className={`group relative flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm transition-colors cursor-pointer border ${
                        active
                          ? 'font-bold'
                          : 'text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] border-transparent font-medium'
                      }`}
                    >
                      <Icon
                        className="h-[18px] w-[18px] shrink-0 transition-colors"
                        style={active ? { color: 'var(--accent-hover)' } : undefined}
                      />
                      {!isNarrow && <span className="flex-1 truncate text-right">{item.label}</span>}
                      {item.badge && item.badge > 0 ? (
                        <span className="tnum flex h-5 min-w-5 items-center justify-center rounded-full bg-rose-600 px-1.5 text-[11px] font-bold text-white">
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

        {/* Bottom Settings + Local-Only MCP Status Pill */}
        <div className="space-y-2 border-t border-[var(--border-subtle)] p-3 safe-bottom">
          <button
            onClick={() => navigateTo('settings')}
            className={`flex w-full items-center gap-3 rounded-xl px-3 py-2.5 text-sm font-medium transition cursor-pointer ${
              page === 'settings'
                ? 'bg-[var(--bg-surface-2)] text-[var(--text-primary)] font-semibold border border-[var(--border-strong)]'
                : 'text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] border border-transparent'
            }`}
          >
            <Settings className="h-[18px] w-[18px] shrink-0 text-[var(--text-muted)]" />
            {!isNarrow && <span>تنظیمات و پشتیبان</span>}
          </button>

          {!isNarrow && (
            <button
              onClick={() => navigateTo('agents')}
              className="flex w-full items-center justify-between rounded-xl bg-[var(--bg-surface-2)] px-3 py-2 text-[11px] transition hover:border-[var(--border-strong)] border border-[var(--border-subtle)] cursor-pointer"
            >
              <div className="flex items-center gap-2">
                <ShieldCheck
                  className={`h-3.5 w-3.5 ${serverOnline ? (sseConnected ? 'text-emerald-500' : 'text-amber-500') : 'text-rose-500'}`}
                />
                <span className="font-medium text-[var(--text-secondary)]">
                  {serverOnline ? 'MCP محلی آماده' : 'سرور قطع است'}
                </span>
              </div>
              <span className="tnum font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">
                127.0.0.1:{port}
              </span>
            </button>
          )}
        </div>
      </>
    );
  };

  return (
    <>
      {/* Desktop Collapsible Rail */}
      <aside
        style={{
          background: 'var(--bg-sidebar)',
          borderLeft: '1px solid var(--border-subtle)',
        }}
        className={`no-print hidden md:flex h-full shrink-0 flex-col transition-all duration-200 ${collapsed ? 'w-[74px]' : 'w-[258px]'}`}
      >
        {renderAsideBody(false)}
      </aside>

      {/* Mobile / Android RTL Slide-Over Drawer */}
      {mobileOpen && (
        <div className="no-print md:hidden fixed inset-0 z-50 flex justify-start">
          <div
            className="fixed inset-0 bg-black/55 backdrop-blur-[2px]"
            onClick={onCloseMobile}
            aria-hidden="true"
          />
          <aside
            style={{
              background: 'var(--bg-sidebar)',
              borderLeft: '1px solid var(--border-strong)',
            }}
            className="relative z-10 flex h-full w-[285px] max-w-[84vw] flex-col shadow-2xl"
          >
            {renderAsideBody(true)}
          </aside>
        </div>
      )}
    </>
  );
};
