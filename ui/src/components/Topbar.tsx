import React from 'react';
import {
  Bell,
  Calendar,
  Command,
  Eye,
  EyeOff,
  Menu,
  MessageSquareText,
  Moon,
  Plus,
  Sparkles,
  Square,
  Sun,
} from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { fmtDigits } from '../lib/format';

const FREELANCE_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'داشبورد مالی', subtitle: 'نمای لحظه‌ای دارایی، سلامت مالی، جریان نقدی و ایجنت‌ها' },
  transactions: { title: 'تراکنش‌ها و دفتر روزنامه', subtitle: 'ثبت، ویرایش، ورود پیامک بانکی و فیلتر هوشمند' },
  import: { title: 'ورود انبوه و مرتب‌سازی اسناد', subtitle: 'آپلود ده‌ها عکس پیامک/رسید، فایل اکسل/CSV/XML/ZIP و مرتب‌سازی با AI یا دستی' },
  accounts: { title: 'حساب‌ها، کارت‌ها و چندارزی', subtitle: 'کارت‌های بانکی ایران، کیف‌پول تتر/ارزی و نرخ تبدیل' },
  freelance: { title: 'استودیو فریلنسری', subtitle: 'کارفرمایان، پروژه‌ها، تایمر زنده کار و صورتحساب PDF' },
  budgets: { title: 'بودجه‌بندی و اهداف پس‌انداز', subtitle: 'کنترل مخارج ماهانه شمسی و پیشرفت اهداف مالی' },
  debts: { title: 'بدهی‌ها، وام‌ها و اشتراک‌ها', subtitle: 'پیگیری تعهدات مالی، اقساط بانکی و ماشین‌حساب وام' },
  reports: { title: 'گزارش‌ها و شبیه‌ساز آینده', subtitle: 'تحلیل ۶ ماهه، شبیه‌ساز جریان نقدی و خروجی اکسل' },
  copilot: { title: 'دستیار هوشمند نِرو', subtitle: 'حافظه دائمی، Vision OCR و اتصال به مدل‌های متن‌باز' },
  agents: { title: 'مرکز ایجنت‌ها، MCP و API', subtitle: '۳۴ ابزار استاندارد MCP، صف تایید انسان، کلیدها و وب‌هوک' },
  settings: { title: 'تنظیمات و پیکربندی', subtitle: 'نسخه شخصی/فریلنسری، ظاهر، مدل‌های هوش مصنوعی و پشتیبان‌گیری' },
};

const PERSONAL_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'خانه و نمای مالی امروز', subtitle: 'خرج مجاز امروز، تقویم مخارج شمسی، اقساط پیش‌رو و اهداف پس‌انداز' },
  transactions: { title: 'خرج و دخل من', subtitle: 'ثبت سریع فارسی، ویرایش و مرور روزبه‌روز هزینه‌ها و درآمدها' },
  import: { title: 'عکس رسید و پیامک بانکی', subtitle: 'آپلود ده‌ها عکس پیامک یا رسید کارتخوان و فایل بانکی با مرتب‌سازی هوشمند یا دستی' },
  accounts: { title: 'کارت‌ها و کیف‌پول من', subtitle: 'موجودی کارت‌های بانکی، حساب پس‌انداز و کیف‌پول نقدی' },
  budgets: { title: 'بودجه ماهانه و پس‌انداز', subtitle: 'سقف خرج هر دسته و پیگیری اهداف پس‌انداز شخصی و خانواده' },
  debts: { title: 'قسط، وام، بدهی و قبوض', subtitle: 'یادآوری اجاره و اقساط ماهانه + ماشین‌حساب دقیق وام بانکی' },
  reports: { title: 'گزارش ماهانه و پیش‌بینی', subtitle: 'پولم کجا رفت؟ روند ۶ ماهه و شبیه‌ساز پس‌انداز آینده' },
  copilot: { title: 'دستیار مالی هوشمند من', subtitle: 'سوال بپرس، تحلیل بگیر و با زبان فارسی خرج و دخلت رو مدیریت کن' },
  agents: { title: 'مرکز ایجنت‌ها، MCP و API', subtitle: '۳۴ ابزار استاندارد MCP، صف تایید انسان، کلیدها و وب‌هوک' },
  settings: { title: 'تنظیمات و انتخاب نسخه', subtitle: 'جابه‌جایی بین نسخه شخصی و فریلنسری، تم، هوش مصنوعی و پشتیبان' },
};

function fmtTimer(sec: number, persian: boolean) {
  const h = Math.floor(sec / 3600);
  const m = Math.floor((sec % 3600) / 60);
  const s = sec % 60;
  const str = `${String(h).padStart(2, '0')}:${String(m).padStart(2, '0')}:${String(s).padStart(2, '0')}`;
  return fmtDigits(str, persian);
}

export const Topbar: React.FC<{ onToggleSidebar: () => void }> = ({ onToggleSidebar }) => {
  const {
    page,
    setPage,
    overview,
    proposals,
    settings,
    isPersonalMode,
    toggleTheme,
    privacyMode,
    togglePrivacyMode,
    openQuickAdd,
    setSmsModalOpen,
    setCmdOpen,
    aiDrawerOpen,
    setAiDrawerOpen,
    activeTimer,
    stopProjectTimer,
  } = useApp();

  const titleMap = isPersonalMode ? PERSONAL_TITLES : FREELANCE_TITLES;
  const meta = titleMap[page] ?? titleMap.dashboard;
  const pendingCount = proposals.filter((p) => p.status === 'pending').length;
  const showBell = !isPersonalMode || settings.show_developer_hub || pendingCount > 0;

  return (
    <header
      style={{
        background: 'var(--bg-sidebar)',
        borderBottom: '1px solid var(--border-subtle)',
      }}
      className="no-print flex h-16 shrink-0 items-center justify-between gap-3 px-5"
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

      {/* Center: Live Timer Pill OR Command Palette trigger */}
      <div className="hidden lg:flex items-center gap-2.5 flex-1 max-w-[440px] justify-center">
        {activeTimer ? (
          <div className="flex items-center gap-2.5 rounded-xl border border-emerald-500/40 bg-emerald-500/12 px-3.5 py-1.5 text-xs">
            <span className="h-2 w-2 rounded-full bg-emerald-400 animate-ping" />
            <span className="max-w-[140px] truncate font-semibold text-emerald-300">{activeTimer.projectTitle}</span>
            <span className="tnum font-mono font-black text-emerald-400" dir="ltr">
              {fmtTimer(activeTimer.elapsedSec, settings.persian_digits)}
            </span>
            <button
              onClick={stopProjectTimer}
              title="توقف و ثبت ساعات روی پروژه"
              className="flex items-center gap-1 rounded-lg bg-emerald-500 px-2 py-0.5 text-[10px] font-bold text-white hover:bg-emerald-400 cursor-pointer"
            >
              <Square className="h-2.5 w-2.5 fill-current" />
              ثبت
            </button>
          </div>
        ) : (
          <button
            onClick={() => setCmdOpen(true)}
            className="flex w-full max-w-[360px] items-center justify-between gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3.5 py-2 text-xs text-[var(--text-muted)] hover:border-[var(--border-strong)] transition cursor-pointer"
          >
            <div className="flex items-center gap-2">
              <Command className="h-3.5 w-3.5 text-indigo-400" />
              <span>جستجو، ثبت فارسی یا فرمان سریع...</span>
            </div>
            <kbd
              className="rounded-md border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-1.5 py-0.5 font-mono text-[10px] text-[var(--text-secondary)]"
              dir="ltr"
            >
              Ctrl+K
            </kbd>
          </button>
        )}
      </div>

      {/* Left side actions */}
      <div className="flex items-center gap-2">
        {overview && (
          <div className="hidden 2xl:flex items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)]">
            <Calendar className="h-3.5 w-3.5 text-indigo-400" />
            <span className="font-medium">
              {fmtDigits(overview.current_jalali_date, settings.persian_digits)} ({overview.current_month_name})
            </span>
          </div>
        )}

        <button
          onClick={() => setSmsModalOpen(true)}
          title="ورود دسته‌ای پیامک بانکی (Alt+S)"
          className="hidden sm:flex h-9 items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 text-xs font-semibold text-[var(--text-secondary)] hover:border-indigo-500/40 hover:text-[var(--text-primary)] transition cursor-pointer"
        >
          <MessageSquareText className="h-3.5 w-3.5 text-emerald-400" />
          <span className="hidden xl:inline">پیامک بانکی</span>
        </button>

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
          onClick={togglePrivacyMode}
          title="حالت حریم خصوصی / محو کردن مبالغ (Alt+P)"
          className={`flex h-9 w-9 items-center justify-center rounded-xl border transition cursor-pointer ${
            privacyMode
              ? 'border-amber-500/50 bg-amber-500/15 text-amber-400'
              : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
          }`}
        >
          {privacyMode ? <EyeOff className="h-4 w-4" /> : <Eye className="h-4 w-4" />}
        </button>

        {showBell && (
          <button
            onClick={() => setPage('agents')}
            title="صف تایید اقدامات ایجنت"
            className="relative flex h-9 w-9 items-center justify-center rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)] transition cursor-pointer"
          >
            <Bell className="h-4 w-4" />
            {pendingCount > 0 && (
              <span className="absolute -top-1 -left-1 flex h-4.5 min-w-4.5 items-center justify-center rounded-full bg-rose-500 px-1 text-[10px] font-bold text-white">
                {fmtDigits(pendingCount, settings.persian_digits)}
              </span>
            )}
          </button>
        )}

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
