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
  dashboard: { title: 'داشبورد نِرو فریلنس', subtitle: 'نمای لحظه‌ای دارایی، پروژه‌ها، جریان نقدی و سلامت مالی' },
  transactions: { title: 'تراکنش‌ها و دفتر روزنامه', subtitle: 'ثبت، ویرایش، ورود پیامک بانکی و فیلتر هوشمند' },
  import: { title: 'ورود انبوه و مرتب‌سازی اسناد', subtitle: 'آپلود ده‌ها عکس پیامک/رسید، فایل اکسل/CSV/XML/ZIP و مرتب‌سازی با AI یا دستی' },
  accounts: { title: 'حساب‌ها، ارز، طلا و کارت‌ها', subtitle: 'کارت‌های بانکی ایران، تتر/دلار، طلای ۱۸ عیار و نرخ تبدیل' },
  freelance: { title: 'پروژه‌ها، مایلستون‌ها، فاکتور و نرخ‌گذاری', subtitle: 'کارفرمایان، فازهای پرداخت، تایمر زنده، صورتحساب PDF و محاسبه‌گر قیمت' },
  accounting: { title: 'دفتر کل دوطرفه، تراز آزمایشی و سود و زیان', subtitle: 'تراز چهارستونی، صورت سود و زیان، ترازنامه، مغایرت‌گیری بانکی و قفل دوره مالی' },
  budgets: { title: 'بودجه‌بندی و اهداف پس‌انداز', subtitle: 'کنترل مخارج ماهانه شمسی و پیشرفت اهداف مالی' },
  debts: { title: 'چک صیادی، بدهی، وام و اشتراک‌ها', subtitle: 'مدیریت چک‌ها، تعهدات مالی، اقساط و ماشین‌حساب وام' },
  reports: { title: 'گزارش‌ها و شبیه‌ساز آینده', subtitle: 'تحلیل ۶ ماهه، شبیه‌ساز جریان نقدی و خروجی اکسل' },
  copilot: { title: 'دستیار هوشمند نِرو فریلنس', subtitle: 'حافظه دائمی، Vision OCR و اتصال به مدل‌های متن‌باز محلی' },
  agents: { title: 'مرکز MCP محلی و API (نِرو فریلنس)', subtitle: '۱۰۰٪ محلی روی 127.0.0.1:4780 — ابزارهای MCP، صف تایید انسان و کلیدها' },
  settings: { title: 'تنظیمات و پشتیبان‌گیری', subtitle: 'پروفایل فاکتور، ظاهر، مدل‌های هوش مصنوعی و خروجی پشتیبان' },
};

const PERSONAL_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'خانه و نمای امروز (نِرو شخصی)', subtitle: 'خرج مجاز امروز، تقویم مخارج شمسی، یادآوری چک و قسط و اهداف پس‌انداز' },
  transactions: { title: 'خرج و دخل من', subtitle: 'ثبت سریع فارسی، ویرایش و مرور روزبه‌روز هزینه‌ها و درآمدها' },
  import: { title: 'عکس رسید و پیامک بانکی', subtitle: 'آپلود ده‌ها عکس پیامک یا رسید کارتخوان و فایل بانکی با مرتب‌سازی هوشمند یا دستی' },
  accounts: { title: 'کارت‌ها، طلا و کیف‌پول من', subtitle: 'موجودی کارت‌های بانکی، پس‌انداز طلا/سکه و کیف‌پول نقدی' },
  budgets: { title: 'بودجه ماهانه، مقایسه و پس‌انداز', subtitle: 'بودجه‌بندی هوشمند ۵۰/۳۰/۲۰، مقایسه ماه قبل و اهداف پس‌انداز' },
  debts: { title: 'چک صیادی، قسط، وام و دُنگ', subtitle: 'مدیریت چک‌ها، تقسیم دُنگ دوستانه، اقساط ماهانه و ماشین‌حساب وام' },
  accounting: { title: 'ترازنامه، تطبیق بانکی و سلامت دفتر', subtitle: 'تطبیق دقیق موجودی کارت با بانک، ترازنامه دارایی و بدهی و قفل دوره' },
  reports: { title: 'گزارش ماهانه و پیش‌بینی', subtitle: 'پولم کجا رفت؟ روند ۶ ماهه و شبیه‌ساز پس‌انداز آینده' },
  copilot: { title: 'دستیار مالی هوشمند من', subtitle: 'سوال بپرس، تحلیل بگیر و با زبان فارسی خرج و دخلت رو مدیریت کن' },
  agents: { title: 'MCP محلی و دستیار شخصی', subtitle: '۱۰۰٪ محلی روی سیستم خودتان (127.0.0.1:4781) — اتصال Claude، Cursor و Ollama' },
  settings: { title: 'تنظیمات و پشتیبان‌گیری', subtitle: 'سقف خرج ماهانه، تم، مدل‌های هوش مصنوعی و خروجی پشتیبان' },
};

const BUSINESS_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'داشبورد نِرو بیزینس (فروشگاه و کسب‌وکار)', subtitle: 'فروش امروز، سود ناخالص و خالص، ارزش انبار و وضعیت مشتریان' },
  pos: { title: 'صندوق فروش سریع (POS) و بارکدخوان', subtitle: 'ثبت فروش فوری، کسر خودکار از انبار، مالیات ارزش افزوده و چاپ فیش/A4' },
  inventory: { title: 'انبارداری، کالاها، میانگین موزون و کاردکس', subtitle: 'مدیریت SKU و بارکد، فاکتور خرید تأمین‌کنندگان و هشدار کم‌موجودی' },
  parties: { title: 'فاکتورهای تجاری و دفتر اشخاص', subtitle: 'فاکتورهای فروش/خرید/مرجوعی و تسویه حساب مشتریان و تأمین‌کنندگان' },
  accounting: { title: 'دفتر کل دوطرفه، تراز آزمایشی، P&L و مغایرت‌گیری', subtitle: 'ترازنامه رسمی، سود و زیان با COGS و VAT، ثبت سند دستی و قفل دوره مالی' },
  transactions: { title: 'تراکنش‌ها و هزینه‌های جاری فروشگاه', subtitle: 'اجاره، حقوق پرسنل، قبوض و گردش کامل حساب‌ها' },
  import: { title: 'ورود انبوه اسناد، رسید کارتخوان و اکسل', subtitle: 'آپلود عکس پیامک و فایل بانکی با مرتب‌سازی هوشمند AI یا دستی' },
  accounts: { title: 'کارتخوان، صندوق نقدی و حساب‌های تجاری', subtitle: 'مدیریت موجودی کارتخوان، صندوق و ذخایر ارزی/طلای کسب‌وکار' },
  debts: { title: 'چک‌های صیادی تجاری و تعهدات', subtitle: 'پیگیری چک‌های دریافتی مشتریان و چک‌های پرداختی به تأمین‌کنندگان' },
  reports: { title: 'گزارش‌های تحلیلی و پیش‌بینی نقدینگی', subtitle: 'روند ۶ ماهه فروش و هزینه، شبیه‌ساز آینده و خروجی اکسل/JSON' },
  copilot: { title: 'دستیار ارشد مالی نِرو بیزینس', subtitle: 'تحلیل فروش، انبار، سودآوری، ارزش افزوده و تراز آزمایشی به فارسی' },
  agents: { title: 'اتصال اختیاری ایجنت خارجی (MCP محلی)', subtitle: '۱۰۰٪ محلی روی 127.0.0.1:4782 — هر زمان نیاز بود ایجنت خارجی متصل کنید' },
  settings: { title: 'تنظیمات فروشگاه و پشتیبان‌گیری', subtitle: 'مشخصات فروشگاه روی فاکتور، نرخ ارزش افزوده، قفل دوره و بازیابی JSON' },
};

const CORPORATE_TITLES: Record<string, { title: string; subtitle: string }> = {
  dashboard: { title: 'داشبورد جامع مدیر مالی (نِرو شرکتی)', subtitle: 'نمای لحظه‌ای خزانه، حقوق و دستمزد، مراکز هزینه، اموال، تنخواه و سودآوری شرکت' },
  payroll: { title: 'حقوق و دستمزد ایران، پرسنل و مراکز هزینه', subtitle: 'بیمه ۷٪/۲۳٪، مالیات حقوق پلکانی، فیش حقوقی قابل چاپ و بودجه مراکز هزینه' },
  assets_petty: { title: 'اموال، دارایی‌های ثابت، استهلاک و تنخواه‌گردان', subtitle: 'استهلاک خودکار ماهانه (مستقیم/نزولی)، تنخواه‌داران و کارتابل تایید اسناد تنخواه' },
  parties: { title: 'فاکتورهای رسمی B2B و دفتر اشخاص حقوقی', subtitle: 'فاکتور رسمی با شناسه ملی، کد اقتصادی، ۱۰٪ ارزش افزوده و تسویه حساب شرکت‌ها' },
  governance: { title: 'سهامداران، گزارش فصلی (ماده ۱۶۹)، جریان نقد و بستن سال مالی', subtitle: 'دفتر سهام، خروجی CSV فصلی، صورت جریان وجوه نقد و سند اختتامیه پایان سال' },
  accounting: { title: 'دفتر کل دوطرفه، تراز آزمایشی، P&L، ترازنامه و مغایرت‌گیری', subtitle: 'حسابداری تعهدی استاندارد با توازن خودکار، ثبت سند دستی و قفل دوره مالی' },
  accounts: { title: 'حساب‌های بانکی حقوقی و خزانه ارزی شرکت', subtitle: 'مدیریت حساب‌های جاری حقوقی، حساب حقوق و ذخایر ارزی شرکت' },
  transactions: { title: 'تراکنش‌ها و هزینه‌های عملیاتی شرکت', subtitle: 'تفکیک بر اساس مراکز هزینه، فیلتر تاریخ شمسی و خروجی اکسل' },
  debts: { title: 'چک‌های صیادی شرکتی و تعهدات مالی', subtitle: 'مدیریت چک‌های دریافتی و پرداختی حقوقی و تسهیلات سازمانی' },
  reports: { title: 'گزارش‌های تحلیلی ۶ ماهه و شبیه‌ساز مالی شرکت', subtitle: 'بررسی روند درآمد و هزینه، باند مالی و پیش‌بینی جریان نقدی' },
  import: { title: 'ورود انبوه صورتحساب بانکی، اکسل و اسناد', subtitle: 'آپلود دسته‌ای فایل‌های بانکی و پیامک‌ها با مرتب‌سازی هوشمند یا دستی' },
  copilot: { title: 'دستیار هوشمند مدیر مالی (CFO Copilot)', subtitle: 'پاسخ‌گویی دقیق بر اساس دفترکل، حقوق، مراکز هزینه و گزارش‌های فصلی' },
  agents: { title: 'اتصال اختیاری ایجنت خارجی (MCP محلی)', subtitle: '۱۰۰٪ محلی روی 127.0.0.1:4783 — اتصال Claude، Cursor و مدل‌های محلی' },
  settings: { title: 'تنظیمات حقوقی شرکت و پشتیبان‌گیری کامل', subtitle: 'مشخصات ثبتی شرکت، شناسه ملی، کد اقتصادی، مدل‌های AI و پشتیبان JSON' },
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
    isBusinessMode,
    isCorporateMode,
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

  const titleMap = isPersonalMode
    ? PERSONAL_TITLES
    : isBusinessMode
    ? BUSINESS_TITLES
    : isCorporateMode
    ? CORPORATE_TITLES
    : FREELANCE_TITLES;
  const meta = titleMap[page] ?? titleMap.dashboard;
  const pendingCount = proposals.filter((p) => p.status === 'pending').length;
  const showBell = !isPersonalMode || settings.show_developer_hub || pendingCount > 0;

  return (
    <header
      style={{
        background: 'var(--bg-sidebar)',
        borderBottom: '1px solid var(--border-subtle)',
      }}
      className="no-print safe-top flex h-14 md:h-16 shrink-0 items-center justify-between gap-2 md:gap-3 px-3.5 md:px-5"
    >
      {/* Right side: toggle + title */}
      <div className="flex items-center gap-2.5 md:gap-3 min-w-0">
        <button
          onClick={onToggleSidebar}
          className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] transition cursor-pointer"
          title="منو"
        >
          <Menu className="h-5 w-5" />
        </button>
        <div className="min-w-0">
          <h1 className="truncate text-sm md:text-base font-bold leading-tight">{meta.title}</h1>
          <p className="hidden truncate text-[11px] text-[var(--text-muted)] md:block">{meta.subtitle}</p>
        </div>
      </div>

      {/* Center: Live Timer Pill OR Command Palette trigger */}
      <div className="hidden lg:flex items-center gap-2.5 flex-1 max-w-[440px] justify-center">
        {activeTimer ? (
          <div className="flex items-center gap-2.5 rounded-xl border border-emerald-500/40 bg-emerald-500/12 px-3.5 py-1.5 text-xs">
            <span className="h-2 w-2 rounded-full bg-emerald-400 animate-ping" />
            <span className="max-w-[140px] truncate font-semibold text-emerald-500">{activeTimer.projectTitle}</span>
            <span className="tnum font-mono font-black text-emerald-500" dir="ltr">
              {fmtTimer(activeTimer.elapsedSec, settings.persian_digits)}
            </span>
            <button
              onClick={stopProjectTimer}
              title="توقف و ثبت ساعات روی پروژه"
              className="flex items-center gap-1 rounded-lg bg-emerald-600 px-2 py-0.5 text-[10px] font-bold text-white hover:bg-emerald-500 cursor-pointer"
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
              <Command className="h-3.5 w-3.5" style={{ color: 'var(--accent-hover)' }} />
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
      <div className="flex items-center gap-1.5 md:gap-2">
        {overview && (
          <div className="hidden 2xl:flex items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] border border-[var(--border-subtle)] px-3 py-1.5 text-xs text-[var(--text-secondary)]">
            <Calendar className="h-3.5 w-3.5" style={{ color: 'var(--accent-hover)' }} />
            <span className="font-medium">
              {fmtDigits(overview.current_jalali_date, settings.persian_digits)} ({overview.current_month_name})
            </span>
          </div>
        )}

        <button
          onClick={() => setSmsModalOpen(true)}
          title="ورود دسته‌ای پیامک بانکی (Alt+S)"
          className="hidden sm:flex h-9 items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 text-xs font-semibold text-[var(--text-secondary)] hover:border-[var(--border-strong)] hover:text-[var(--text-primary)] transition cursor-pointer"
        >
          <MessageSquareText className="h-3.5 w-3.5 text-emerald-500" />
          <span className="hidden xl:inline">پیامک بانکی</span>
        </button>

        <button onClick={() => openQuickAdd('expense')} className="btn-primary !py-2 !px-3 md:!px-3.5 !text-xs">
          <Plus className="h-4 w-4" />
          <span className="hidden sm:inline">ثبت سریع</span>
        </button>

        <button
          onClick={() => setAiDrawerOpen(!aiDrawerOpen)}
          title="دستیار هوش مصنوعی (Ctrl+J)"
          style={
            aiDrawerOpen
              ? { background: 'var(--accent-primary)', color: 'var(--accent-contrast)', borderColor: 'transparent' }
              : { background: 'var(--accent-soft)', color: 'var(--accent-hover)', borderColor: 'var(--accent-border)' }
          }
          className="flex h-9 items-center gap-1.5 rounded-xl border px-2.5 md:px-3 text-xs font-semibold transition cursor-pointer"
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
