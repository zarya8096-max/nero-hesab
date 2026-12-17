import React, { useEffect, useState } from 'react';
import {
  ArrowLeftRight,
  BarChart3,
  Bot,
  Briefcase,
  Building2,
  CreditCard,
  EyeOff,
  FolderInput,
  Landmark,
  LayoutDashboard,
  MessageSquareText,
  Moon,
  Package,
  PieChart,
  Plus,
  ReceiptText,
  Scale,
  Search,
  Settings,
  ShoppingCart,
  Sparkles,
  Store,
  Users,
  Wallet,
  Wand2,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { IS_BUSINESS_APP, IS_CORPORATE_APP, IS_FREELANCE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { fmtMoney } from '../lib/format';
import type { ParsedPersianTx } from '../lib/types';

export const CommandPalette: React.FC = () => {
  const {
    cmdOpen,
    setCmdOpen,
    setPage,
    openQuickAdd,
    setSmsModalOpen,
    togglePrivacyMode,
    toggleTheme,
    setAiDrawerOpen,
    setSplitModalOpen,
    settings,
    refreshAll,
    pushToast,
  } = useApp();
  const [query, setQuery] = useState('');
  const [parsed, setParsed] = useState<ParsedPersianTx | null>(null);
  const [executing, setExecuting] = useState(false);

  useEffect(() => {
    if (cmdOpen) {
      setQuery('');
      setParsed(null);
    }
  }, [cmdOpen]);

  useEffect(() => {
    if (!cmdOpen || query.trim().length < 4) {
      setParsed(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.parsePersian(query.trim());
        setParsed(res.amount ? res : null);
      } catch {
        setParsed(null);
      }
    }, 200);
    return () => clearTimeout(timer);
  }, [query, cmdOpen]);

  if (!cmdOpen) return null;

  const actions: { id: string; label: string; group: string; icon: React.FC<{ className?: string }>; run: () => void }[] = [
    { id: 'new_exp', label: 'ثبت هزینه جدید', group: 'عملیات سریع', icon: Plus, run: () => openQuickAdd('expense') },
    { id: 'new_inc', label: 'ثبت درآمد جدید', group: 'عملیات سریع', icon: Plus, run: () => openQuickAdd('income') },
    { id: 'new_trf', label: 'انتقال بین حساب‌ها / تبدیل ارز', group: 'عملیات سریع', icon: ArrowLeftRight, run: () => openQuickAdd('transfer') },
    { id: 'sms_imp', label: 'ورود دسته‌ای پیامک‌های بانکی ایران (Alt+S)', group: 'عملیات سریع', icon: MessageSquareText, run: () => setSmsModalOpen(true) },
    { id: 'privacy', label: 'حالت حریم خصوصی / مخفی‌کردن مبالغ (Alt+P)', group: 'عملیات سریع', icon: EyeOff, run: togglePrivacyMode },
    { id: 'open_ai', label: 'باز کردن دستیار هوش مصنوعی (Ctrl+J)', group: 'عملیات سریع', icon: Sparkles, run: () => setAiDrawerOpen(true) },
    { id: 'theme', label: 'تغییر تم تیره / روشن', group: 'عملیات سریع', icon: Moon, run: toggleTheme },
    ...(IS_PERSONAL_APP
      ? [{ id: 'split_dong', label: 'تقسیم دُنگ و خرج مشترک با دوستان', group: 'عملیات سریع', icon: Users, run: () => setSplitModalOpen(true) }]
      : []),
    {
      id: 'p_dash',
      label: IS_PERSONAL_APP
        ? 'خانه و نمای امروز'
        : IS_BUSINESS_APP
        ? 'داشبورد فروشگاه (نِرو بیزینس)'
        : IS_CORPORATE_APP
        ? 'داشبورد مدیر مالی (نِرو شرکتی)'
        : 'داشبورد فریلنس',
      group: 'صفحات',
      icon: IS_BUSINESS_APP ? Store : IS_CORPORATE_APP ? Building2 : LayoutDashboard,
      run: () => setPage('dashboard'),
    },
    ...(IS_BUSINESS_APP
      ? [
          { id: 'p_pos', label: 'صندوق فروش سریع (POS) و بارکدخوان', group: 'فروشگاه', icon: ShoppingCart, run: () => setPage('pos') },
          { id: 'p_inv', label: 'انبارداری، کالاها و کاردکس میانگین موزون', group: 'فروشگاه', icon: Package, run: () => setPage('inventory') },
          { id: 'p_pty', label: 'فاکتورهای فروش/خرید و دفتر اشخاص', group: 'فروشگاه', icon: Users, run: () => setPage('parties') },
        ]
      : []),
    ...(IS_CORPORATE_APP
      ? [
          { id: 'p_pay', label: 'حقوق و دستمزد، پرسنل و مراکز هزینه', group: 'شرکتی', icon: Users, run: () => setPage('payroll') },
          { id: 'p_ast', label: 'اموال، دارایی‌های ثابت، استهلاک و تنخواه‌گردان', group: 'شرکتی', icon: Wallet, run: () => setPage('assets_petty') },
          { id: 'p_pty', label: 'فاکتورهای رسمی B2B و اشخاص حقوقی', group: 'شرکتی', icon: ReceiptText, run: () => setPage('parties') },
          { id: 'p_gov', label: 'سهامداران، گزارش فصلی ماده ۱۶۹ و بستن سال مالی', group: 'شرکتی', icon: Landmark, run: () => setPage('governance') },
        ]
      : []),
    ...(IS_FREELANCE_APP
      ? [{ id: 'p_free', label: 'پروژه‌ها، مایلستون‌ها، فاکتور و نرخ‌گذاری', group: 'صفحات', icon: Briefcase, run: () => setPage('freelance') }]
      : []),
    { id: 'p_acc_pro', label: 'دفتر کل دوطرفه، تراز آزمایشی، سود و زیان و ترازنامه', group: 'حسابداری', icon: Scale, run: () => setPage('accounting') },
    { id: 'p_tx', label: IS_PERSONAL_APP ? 'خرج و دخل من' : 'تراکنش‌ها و هزینه‌ها', group: 'صفحات', icon: ArrowLeftRight, run: () => setPage('transactions') },
    { id: 'p_imp', label: 'عکس رسید و ورود انبوه (عکس‌ها، اکسل، پیامک، ZIP)', group: 'صفحات', icon: FolderInput, run: () => setPage('import') },
    { id: 'p_acc', label: IS_CORPORATE_APP ? 'حساب‌های بانکی حقوقی و خزانه' : 'حساب‌ها، کارت‌ها، طلا و کیف‌پول', group: 'صفحات', icon: CreditCard, run: () => setPage('accounts') },
    ...((IS_PERSONAL_APP || IS_FREELANCE_APP)
      ? [{ id: 'p_bdg', label: 'بودجه‌بندی و اهداف پس‌انداز', group: 'صفحات', icon: PieChart, run: () => setPage('budgets') }]
      : []),
    { id: 'p_debt', label: 'چک صیادی، قسط، وام و تعهدات', group: 'صفحات', icon: ReceiptText, run: () => setPage('debts') },
    { id: 'p_rep', label: 'گزارش‌های ۶ ماهه و شبیه‌ساز مالی', group: 'صفحات', icon: BarChart3, run: () => setPage('reports') },
    { id: 'p_cop', label: 'دستیار هوشمند کامل', group: 'هوش مصنوعی', icon: Sparkles, run: () => setPage('copilot') },
    { id: 'p_ag', label: 'مرکز MCP محلی و اتصال ایجنت', group: 'هوش مصنوعی', icon: Bot, run: () => setPage('agents') },
    { id: 'p_set', label: 'تنظیمات و پشتیبان‌گیری JSON', group: 'سیستم', icon: Settings, run: () => setPage('settings') },
  ];

  const q = query.trim().toLowerCase();
  const filtered = q ? actions.filter((a) => a.label.toLowerCase().includes(q) || a.group.includes(q)) : actions;

  const commitParsed = async () => {
    if (!parsed || !parsed.amount || !parsed.matched_account_id) return;
    setExecuting(true);
    try {
      if (parsed.kind === 'transfer' && parsed.matched_to_account_id) {
        await api.transferFunds({
          from_account_id: parsed.matched_account_id,
          to_account_id: parsed.matched_to_account_id,
          amount: parsed.amount,
          title: parsed.title,
        });
      } else {
        await api.createTransaction({
          kind: parsed.kind === 'transfer' ? 'expense' : parsed.kind,
          amount: parsed.amount,
          account_id: parsed.matched_account_id,
          category_id: parsed.matched_category_id ?? undefined,
          title: parsed.title,
        });
      }
      await refreshAll();
      pushToast('ثبت هوشمند انجام شد', `${parsed.title} • ${fmtMoney(parsed.amount, parsed.currency, settings)}`, 'success');
      setCmdOpen(false);
    } catch (err) {
      pushToast('خطا در ثبت سریع', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    } finally {
      setExecuting(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-start justify-center bg-black/60 px-4 pt-[12vh] backdrop-blur-sm"
      onClick={() => setCmdOpen(false)}
    >
      <div
        className="surface-card animate-in w-full max-w-xl overflow-hidden shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center gap-3 border-b border-[var(--border-subtle)] px-4 py-3.5">
          <Search className="h-4.5 w-4.5 text-indigo-400" />
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter' && parsed?.amount && parsed.matched_account_id) {
                e.preventDefault();
                commitParsed();
              } else if (e.key === 'Enter' && filtered.length > 0) {
                e.preventDefault();
                filtered[0].run();
                setCmdOpen(false);
              }
            }}
            placeholder="نام صفحه، فرمان، یا تراکنش فارسی بنویسید (مثلاً «۳۰۰ هزار تومن ناهار از بلو»)..."
            className="w-full bg-transparent text-sm text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none"
            autoFocus
          />
          <kbd className="rounded-md bg-[var(--bg-surface-2)] px-2 py-0.5 font-mono text-[10px] text-[var(--text-muted)]">
            ESC
          </kbd>
        </div>

        <div className="max-h-[420px] overflow-y-auto p-2">
          {parsed && parsed.amount && parsed.matched_account_id && (
            <button
              onClick={commitParsed}
              disabled={executing}
              className="mb-2 flex w-full items-center justify-between gap-3 rounded-xl border border-indigo-500/35 bg-indigo-500/10 px-3.5 py-3 text-right transition hover:bg-indigo-500/20 cursor-pointer"
            >
              <div className="flex items-center gap-3">
                <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
                  <Wand2 className="h-4 w-4" />
                </div>
                <div>
                  <div className="text-xs font-bold text-[var(--text-primary)]">
                    ثبت فوری {parsed.kind === 'income' ? 'درآمد' : parsed.kind === 'transfer' ? 'انتقال' : 'هزینه'}:{' '}
                    {parsed.title}
                  </div>
                  <div className="tnum text-[11px] text-[var(--text-secondary)]">
                    {fmtMoney(parsed.amount, parsed.currency, settings)} • حساب: {parsed.account_hint}
                    {parsed.matched_category_name ? ` • دسته: ${parsed.matched_category_name}` : ''}
                  </div>
                </div>
              </div>
              <span className="rounded-lg bg-indigo-500 px-2.5 py-1 text-[11px] font-bold text-white">
                {executing ? '...' : 'Enter ↵'}
              </span>
            </button>
          )}

          {filtered.map((item) => {
            const Icon = item.icon;
            return (
              <button
                key={item.id}
                onClick={() => {
                  item.run();
                  setCmdOpen(false);
                }}
                className="flex w-full items-center justify-between rounded-xl px-3 py-2.5 text-sm text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] cursor-pointer"
              >
                <div className="flex items-center gap-2.5">
                  <Icon className="h-4 w-4 text-indigo-400" />
                  <span className="font-medium">{item.label}</span>
                </div>
                <span className="text-[11px] text-[var(--text-muted)]">{item.group}</span>
              </button>
            );
          })}

          {filtered.length === 0 && !parsed && (
            <div className="py-10 text-center text-xs text-[var(--text-muted)]">
              موردی یافت نشد — می‌توانید مستقیم از دستیار هوشمند بپرسید!
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
