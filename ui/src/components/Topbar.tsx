import React from 'react';
import { Bell, Calendar, Command, Menu, Moon, Plus, Sparkles, Sun } from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { fmtDigits } from '../lib/format';

const PAGE_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'داشبورد مالی', subtitle: 'نمای لحظه‌ای دارایی، جریان نقدی و فعالیت ایجنت‌ها' },
  transactions: { title: 'تراکنش‌ها و دفتر روزنامه', subtitle: 'ثبت، جستجو و مدیریت دقیق درآمد، هزینه و انتقال‌ها' },
  accounts: { title: 'حساب‌ها، کارت‌ها و چندارزی', subtitle: 'کارت‌های بانکی ایران، کیف‌پول تتر/ارزی و نرخ تبدیل' },
  freelance: { title: 'استودیو فریلنسری', subtitle: 'مدیریت کارفرمایان، پروژه‌ها و صدور صورتحساب قابل چاپ' },
  budgets: { title: 'بودجه‌بندی و اهداف پس‌انداز', subtitle: 'کنترل مخارج ماهانه شمسی و پیشرفت اهداف مالی' },
  debts: { title: 'بدهی‌ها، طلب‌ها و اشتراک‌ها', subtitle: 'پیگیری تعهدات مالی، اقساط و پرداخت‌های دوره‌ای' },
  reports: { title: 'گزارش‌ها و تحلیل مالی', subtitle: 'تراز ماهانه، سودآوری فریلنسری، باند مالی و خروجی اکسل' },
  copilot: { title: 'دستیار هوشمند نِرو', subtitle: 'متصل به مدل‌های متن‌باز محلی (Ollama) و API های ابری' },
  agents: { title: 'مرکز ایجنت‌ها، MCP و API', subtitle: 'اتصال مستقیم ایجنت‌ها، صف تایید انسان، کلیدهای امنیتی و وب‌هوک' },
  settings: { title: 'تنظیمات و پیکربندی', subtitle: 'ظاهر، واحد پول، مدل‌های هوش مصنوعی و پشتیبان‌گیری' },
};

export const Topbar: React.FC<{ onToggleSidebar: () => void }> = ({ onToggleSidebar }) => {
  const {
    page,
    setPage,
    overview,
    proposals,
    settings,
    toggleTheme,
    openQuickAdd,
    setCmdOpen,
    aiDrawerOpen,
    setAiDrawerOpen,
  } = useApp();

  const meta = PAGE_TITLES[page] ?? PAGE_TITLES.dashboard;
  const pendingCount = proposals.filter((p) => p.status === 'pending').length;

  return (
    <header
      style={{
        background: 'var(--bg-sidebar)',
        borderBottom: '1px solid var(--border-subtle)',
      }}
      className="no-print flex h-16 shrink-0 items-center justify-between gap-4 px-5"
    >
      {/* Right side: toggle + title */}
      <div className="flex items-center gap-3 min-w-0">
        <button
          onClick={onToggleSidebar}
          className="flex h-9 w-9 items-center justify-center rounded-xl text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] transition cursor-pointer"
          title="جمع کردن منو"
        >
          <Menu className="h-5 w-5" />
        </button>
        <div className="min-w-0">
          <h1 className="truncate text-base font-bold leading-tight">{meta.title}</h1>
          <p className="hidden truncate text-[11px] text-[var(--text-muted)] md:block">{meta.subtitle}</p>
        </div>
      </div>

      {/* Center: Raycast-style Command Palette bar */}
      <button
        onClick={() => setCmdOpen(true)}
        className="hidden lg:flex w-full max-w-[360px] items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3.5 py-2 text-xs text-[var(--text-muted)] hover:border-[var(--border-strong)] transition cursor-pointer"
      >
        <div className="flex items-center gap-2">
          <Command className="h-3.5 w-3.5 text-indigo-400" />
          <span>جستجو، ثبت سریع فارسی یا فرمان...</span>
        </div>
        <kbd
          className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
          dir="ltr"
        >
          Ctrl+K
        </kbd>
      </button>

      {/* Left side: Date, Quick Add, AI Drawer, Proposals Bell, Theme */}
      <div className="flex items-center gap-2">
        {overview && (
          <div className="hidden xl:flex items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)]">
            <Calendar className="h-3.5 w-3.5 text-indigo-400" />
            <span className="tnum font-medium">
              {fmtDigits(overview.current_jalali_date, settings.persian_digits)} ({overview.current_month_name})
            </span>
          </div>
        )}

        <button onClick={() => openQuickAdd('expense')} className="btn-primary !py-2 !px-3.5 !text-xs">
          <Plus className="h-4 w-4" />
          <span>ثبت سریع</span>
        </button>

        <button
          onClick={() => setAiDrawerOpen(!aiDrawerOpen)}
          title="دستیار هوش مصنوعی (Ctrl+J)"
          className={`flex h-9 items-center gap-1.5 rounded-xl border px-3 text-xs font-semibold transition cursor-pointer ${
            aiDrawerOpen
              ? 'ai-gradient border-transparent text-white shadow-md shadow-indigo-500/30'
              : 'border-indigo-500/30 bg-indigo-500/10 text-indigo-400 hover:bg-indigo-500/20'
          }`}
        >
          <Sparkles className="h-3.5 w-3.5" />
          <span className="hidden sm:inline">دستیار AI</span>
        </button>

        <button
          onClick={() => setPage('agents')}
          title="صف تایید اقدامات ایجنت"
          className="relative flex h-9 w-9 items-center justify-center rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition cursor-pointer"
        >
          <Bell className="h-4 w-4" />
          {pendingCount > 0 && (
            <span className="tnum absolute -top-1 -left-1 flex h-4.5 min-w-4.5 items-center justify-center rounded-full bg-rose-500 px-1 text-[10px] font-bold text-white">
              {fmtDigits(pendingCount, settings.persian_digits)}
            </span>
          )}
        </button>

        <button
          onClick={toggleTheme}
          title="تغییر تم روشن / تیره"
          className="flex h-9 w-9 items-center justify-center rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition cursor-pointer"
        >
          {settings.theme === 'light' ? <Moon className="h-4 w-4" /> : <Sun className="h-4 w-4" />}
        </button>
      </div>
    </header>
  );
};
