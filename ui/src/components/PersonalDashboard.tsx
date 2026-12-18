import React, { useEffect, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  ArrowDownLeft,
  ArrowLeft,
  ArrowLeftRight,
  ArrowUpRight,
  CalendarDays,
  Camera,
  Check,
  CheckCircle2,
  Clock,
  Coffee,
  Fuel,
  HeartPulse,
  MessageSquareText,
  Pencil,
  PiggyBank,
  Plus,
  ShieldCheck,
  ShoppingBag,
  ShoppingCart,
  Sparkles,
  Target,
  Users,
  Utensils,
  Wallet,
  Car,
} from 'lucide-react';
import { Cell, Pie, PieChart, ResponsiveContainer, Tooltip } from 'recharts';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { DailyCalendarPoint, PersonalPortfolioReport, Transaction } from '../lib/types';
import { BankCard } from './BankCard';

const EVERYDAY_CHIPS = [
  { label: 'سوپرمارکت', title: 'خرید سوپرمارکت', kind: 'expense' as const, categoryId: 'cat_exp_food', icon: ShoppingCart, color: 'text-amber-600 dark:text-amber-400 bg-amber-500/10 border-amber-500/25' },
  { label: 'کافه و قهوه', title: 'کافه و قهوه', kind: 'expense' as const, categoryId: 'cat_exp_fun', icon: Coffee, color: 'text-teal-600 dark:text-teal-400 bg-teal-500/10 border-teal-500/25' },
  { label: 'اسنپ و تاکسی', title: 'اسنپ و تاکسی', kind: 'expense' as const, categoryId: 'cat_exp_transport', icon: Car, color: 'text-sky-600 dark:text-sky-400 bg-sky-500/10 border-sky-500/25' },
  { label: 'غذا و ناهار', title: 'ناهار / غذا', kind: 'expense' as const, categoryId: 'cat_exp_food', icon: Utensils, color: 'text-orange-600 dark:text-orange-400 bg-orange-500/10 border-orange-500/25' },
  { label: 'بنزین', title: 'بنزین', kind: 'expense' as const, categoryId: 'cat_exp_transport', icon: Fuel, color: 'text-slate-600 dark:text-slate-300 bg-slate-500/10 border-slate-500/25' },
  { label: 'داروخانه', title: 'داروخانه', kind: 'expense' as const, categoryId: 'cat_exp_health', icon: HeartPulse, color: 'text-emerald-600 dark:text-emerald-400 bg-emerald-500/10 border-emerald-500/25' },
  { label: 'خرید روزمره', title: 'خرید روزانه', kind: 'expense' as const, categoryId: 'cat_exp_shopping', icon: ShoppingBag, color: 'text-rose-600 dark:text-rose-400 bg-rose-500/10 border-rose-500/25' },
  { label: 'واریز حقوق', title: 'واریز حقوق / درآمد', kind: 'income' as const, categoryId: 'cat_inc_salary', icon: Wallet, color: 'text-emerald-600 dark:text-emerald-300 bg-emerald-500/15 border-emerald-500/35' },
];

export const PersonalDashboard: React.FC = () => {
  const {
    overview,
    insights,
    personalSummary,
    cheques,
    accounts,
    settings,
    updateSettings,
    setPage,
    openQuickAdd,
    setSmsModalOpen,
    setSplitModalOpen,
    setEditingTx,
    setAiDrawerOpen,
    refreshAll,
    refreshTrigger,
    pushToast,
  } = useApp();

  const [recentTx, setRecentTx] = useState<Transaction[]>([]);
  const [portfolio, setPortfolio] = useState<PersonalPortfolioReport | null>(null);
  const [selectedDay, setSelectedDay] = useState<DailyCalendarPoint | null>(null);
  const [dayTxs, setDayTxs] = useState<Transaction[]>([]);
  const [editingCap, setEditingCap] = useState(false);
  const [capInput, setCapInput] = useState('');
  const [payingBillId, setPayingBillId] = useState<string | null>(null);
  const [contributingGoalId, setContributingGoalId] = useState<string | null>(null);

  useEffect(() => {
    api.listTransactions({ limit: 8 }).then(setRecentTx).catch(() => {});
    api.getPersonalPortfolio().then(setPortfolio).catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    if (!selectedDay) {
      setDayTxs([]);
      return;
    }
    api
      .listTransactions({ from_date: selectedDay.iso_date, to_date: selectedDay.iso_date, limit: 30 })
      .then(setDayTxs)
      .catch(() => setDayTxs([]));
  }, [selectedDay, refreshTrigger]);

  if (!overview || !personalSummary) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-[var(--text-muted)]">
        در حال آماده‌سازی داشبورد شخصی...
      </div>
    );
  }

  const ps = personalSummary;
  const spentPct =
    ps.monthly_budget_cap_irt > 0
      ? Math.min(100, Math.round((ps.monthly_spent_irt / ps.monthly_budget_cap_irt) * 100))
      : 0;

  const statusMeta =
    ps.safe_to_spend_status === 'comfortable'
      ? {
          badge: 'خیالت راحته',
          badgeClass: 'bg-emerald-500/20 text-emerald-100 border-emerald-300/30',
          gradient: '#144432',
          barColor: 'bg-emerald-400',
        }
      : ps.safe_to_spend_status === 'caution'
      ? {
          badge: 'مدیریت‌شده خرج کن',
          badgeClass: 'bg-amber-500/20 text-amber-100 border-amber-300/30',
          gradient: '#523415',
          barColor: 'bg-amber-400',
        }
      : {
          badge: 'نزدیک سقف بودجه',
          badgeClass: 'bg-rose-500/20 text-rose-100 border-rose-300/30',
          gradient: '#541926',
          barColor: 'bg-rose-400',
        };

  const handleSaveCap = async (e: React.FormEvent) => {
    e.preventDefault();
    const val = Math.max(0, Number(toLatinDigits(capInput).replace(/,/g, '')) || 0);
    await updateSettings({ ...settings, monthly_spending_goal_irt: val });
    setEditingCap(false);
    pushToast(
      'سقف خرج ماهانه بروز شد',
      val > 0 ? `سقف جدید: ${fmtMoney(val, 'IRT', settings)}` : 'محاسبه خودکار از روی بودجه‌ها و درآمد فعال شد',
      'success'
    );
    await refreshAll();
  };

  const handlePayBill = async (id: string, title: string) => {
    setPayingBillId(id);
    try {
      await api.payRecurring(id);
      pushToast('پرداخت ثبت شد', `${title} از حساب کسر شد و سررسید به ماه بعد رفت`, 'success');
      await refreshAll();
    } catch (e) {
      pushToast('خطا', e instanceof Error ? e.message : 'ثبت پرداخت ناموفق بود', 'error');
    } finally {
      setPayingBillId(null);
    }
  };

  const handleQuickGoalContribute = async (goalId: string, title: string, amount: number) => {
    setContributingGoalId(goalId);
    try {
      await api.contributeGoal(goalId, amount);
      pushToast('آفرین! پس‌انداز اضافه شد', `+${fmtMoney(amount, 'IRT', settings)} به «${title}»`, 'success');
      await refreshAll();
    } finally {
      setContributingGoalId(null);
    }
  };

  const heatColor = (intensity: number, isToday: boolean, isSelected: boolean) => {
    const ring = isSelected
      ? 'ring-2 ring-[var(--accent-primary)] ring-offset-1 ring-offset-[var(--bg-surface)]'
      : isToday
      ? 'ring-2 ring-emerald-500'
      : '';
    switch (intensity) {
      case 1:
        return `bg-emerald-500/15 border-emerald-500/25 text-[var(--text-primary)] ${ring}`;
      case 2:
        return `bg-teal-500/20 border-teal-500/35 text-[var(--text-primary)] ${ring}`;
      case 3:
        return `bg-amber-500/25 border-amber-500/40 text-[var(--text-primary)] ${ring}`;
      case 4:
        return `bg-rose-500/30 border-rose-500/45 text-[var(--text-primary)] ${ring}`;
      default:
        return `bg-[var(--bg-surface-2)]/70 border-[var(--border-subtle)] text-[var(--text-secondary)] ${ring}`;
    }
  };

  // Filter out freelance-only alerts in Personal Mode so messaging stays 100% everyday & calm
  const personalAlerts = (insights?.alerts ?? []).filter((a) => a.category !== 'فریلنسری');
  const soonCheques = cheques.filter((c) => c.status === 'pending' && c.days_until_due <= 10);

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Upcoming Sayad Cheques Warning Banner */}
      {soonCheques.length > 0 && (
        <div
          onClick={() => setPage('debts')}
          className="flex cursor-pointer flex-wrap items-center justify-between gap-3 rounded-2xl border border-amber-500/35 bg-amber-500/10 px-4 py-3 text-xs transition hover:bg-amber-500/15"
        >
          <div className="flex items-center gap-2.5">
            <AlertTriangle className="h-4.5 w-4.5 shrink-0 text-amber-400" />
            <span>
              <b>یادآوری چک صیادی:</b> چک {soonCheques[0].kind === 'payable' ? 'پرداختی به' : 'دریافتی از'}{' '}
              <b>{soonCheques[0].party_name}</b> به مبلغ{' '}
              <b className="tnum">{fmtMoney(soonCheques[0].amount, soonCheques[0].currency, settings)}</b> (سررسید{' '}
              <span className="tnum">{fmtDigits(soonCheques[0].jalali_due_date, settings.persian_digits)}</span>)
            </span>
          </div>
          <span className="font-bold text-amber-300">مدیریت چک‌ها ←</span>
        </div>
      )}
      {/* HERO ROW: Safe-to-Spend Today + Net Worth & 1-Tap Everyday Quick Chips */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Safe-to-Spend Today Hero Card */}
        <div
          style={{ background: statusMeta.gradient, border: '1px solid rgba(255,255,255,0.12)' }}
          className="relative flex flex-col justify-between overflow-hidden rounded-2xl p-5 md:p-6 text-white xl:col-span-7"
        >

          <div className="relative z-10 flex flex-wrap items-start justify-between gap-3">
            <div>
              <div className="flex items-center gap-2">
                <span className="text-xs font-medium text-emerald-100/85">
                  خرج مجاز امروز ({fmtDigits(ps.current_day, settings.persian_digits)} {ps.month_name})
                </span>
                <span className={`rounded-full border px-2.5 py-0.5 text-[10px] font-bold ${statusMeta.badgeClass}`}>
                  {statusMeta.badge}
                </span>
              </div>
              <div className="tnum mt-2.5 text-3xl font-black tracking-tight sm:text-4xl">
                {fmtMoney(ps.safe_to_spend_today_irt, 'IRT', settings)}
              </div>
              <p className="mt-1.5 text-xs text-white/75">
                با در نظر گرفتن سقف خرج ماهانه و اقساط پیش‌رو، امروز تا این مبلغ با خیال راحت می‌تونی خرج کنی.
              </p>
            </div>

            <div className="flex flex-col items-end gap-1.5">
              <div className="flex items-center gap-1.5 rounded-xl bg-white/10 px-3 py-1.5 text-[11px] font-semibold backdrop-blur-md">
                <Clock className="h-3.5 w-3.5 text-emerald-300" />
                <span className="tnum">{fmtDigits(ps.days_remaining, settings.persian_digits)} روز تا پایان ماه</span>
              </div>
              {insights && (
                <div className="flex items-center gap-1.5 rounded-xl bg-white/10 px-3 py-1 text-[11px] font-semibold backdrop-blur-md">
                  <Activity className="h-3.5 w-3.5 text-amber-300" />
                  <span className="tnum">
                    سلامت مالی: {fmtDigits(insights.health_score, settings.persian_digits)}/۱۰۰
                  </span>
                </div>
              )}
            </div>
          </div>

          {/* Monthly Budget Cap Progress */}
          <div className="relative z-10 mt-5 space-y-2 rounded-2xl bg-black/20 p-3.5 backdrop-blur-sm">
            <div className="flex flex-wrap items-center justify-between gap-2 text-[11px] text-white/85">
              <span className="tnum">
                خرج این ماه: <b>{fmtMoney(ps.monthly_spent_irt, 'IRT', settings)}</b> از سقف{' '}
                <b>{fmtMoney(ps.monthly_budget_cap_irt, 'IRT', settings)}</b>
              </span>
              <div className="flex items-center gap-2">
                <span className="tnum font-bold">{fmtDigits(spentPct, settings.persian_digits)}٪</span>
                <button
                  type="button"
                  onClick={() => {
                    setCapInput(String(settings.monthly_spending_goal_irt || Math.round(ps.monthly_budget_cap_irt)));
                    setEditingCap((v) => !v);
                  }}
                  className="flex items-center gap-1 rounded-lg bg-white/10 px-2 py-0.5 text-[10px] hover:bg-white/20 cursor-pointer"
                >
                  <Pencil className="h-2.5 w-2.5" />
                  تنظیم سقف ماه
                </button>
              </div>
            </div>
            <div className="h-2.5 w-full overflow-hidden rounded-full bg-white/15">
              <div className={`h-full rounded-full transition-all duration-500 ${statusMeta.barColor}`} style={{ width: `${spentPct}%` }} />
            </div>

            {editingCap && (
              <form onSubmit={handleSaveCap} className="mt-2 flex items-center gap-2 pt-1">
                <input
                  value={capInput}
                  onChange={(e) => setCapInput(e.target.value)}
                  placeholder="سقف خرج ماهانه (تومان — صفر = خودکار)"
                  className="flex-1 rounded-xl border border-white/20 bg-black/30 px-3 py-1.5 text-xs text-white placeholder:text-white/50 outline-none tnum"
                  dir="ltr"
                  autoFocus
                />
                <button
                  type="submit"
                  className="rounded-xl bg-emerald-500 px-3 py-1.5 text-xs font-bold text-white hover:bg-emerald-400 cursor-pointer"
                >
                  ذخیره
                </button>
              </form>
            )}

            <div className="flex flex-wrap items-center justify-between gap-3 pt-1 text-[11px] text-white/70">
              <span className="tnum">خرج امروز: {fmtMoney(ps.today_spent_irt, 'IRT', settings)}</span>
              <span className="tnum">
                اقساط و قبوض پیش‌رو: {fmtMoney(ps.upcoming_bills_irt, 'IRT', settings)}
                {(ps.upcoming_cheques_irt ?? 0) > 0 && (
                  <span className="mr-1 text-amber-200/90">
                    (شامل {fmtMoney(ps.upcoming_cheques_irt ?? 0, 'IRT', settings)} چک)
                  </span>
                )}
              </span>
              <span className="tnum">باقیمانده امن ماه: {fmtMoney(ps.safe_to_spend_total_irt, 'IRT', settings)}</span>
            </div>
          </div>

          {/* Primary Action Strip */}
          <div className="relative z-10 mt-5 flex flex-wrap gap-2">
            <button
              onClick={() => openQuickAdd('expense')}
              className="flex flex-1 min-w-[110px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <ArrowUpRight className="h-4 w-4 text-rose-300" />
              ثبت خرج
            </button>
            <button
              onClick={() => openQuickAdd('income')}
              className="flex flex-1 min-w-[110px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <ArrowDownLeft className="h-4 w-4 text-emerald-300" />
              ثبت درآمد
            </button>
            <button
              onClick={() => openQuickAdd('transfer')}
              className="flex flex-1 min-w-[110px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <ArrowLeftRight className="h-4 w-4 text-sky-300" />
              کارت به کارت
            </button>
            <button
              onClick={() => setSplitModalOpen(true)}
              className="flex flex-1 min-w-[100px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <Users className="h-4 w-4 text-amber-300" />
              تقسیم دُنگ
            </button>
            <button
              onClick={() => setPage('import')}
              className="flex flex-1 min-w-[120px] items-center justify-center gap-1.5 rounded-xl bg-emerald-400/25 border border-emerald-300/35 px-3 py-2.5 text-xs font-bold text-white hover:bg-emerald-400/35 transition cursor-pointer"
            >
              <Camera className="h-4 w-4 text-emerald-200" />
              عکس رسید و پیامک
            </button>
          </div>
        </div>

          {/* Right Card: Total Balance + Portfolio Allocation + Quick Chips */}
        <div className="surface-card flex flex-col justify-between p-5 xl:col-span-5 space-y-4">
          <div className="flex items-start justify-between gap-2">
            <div>
              <span className="text-xs font-medium text-[var(--text-secondary)]">کل موجودی کارت‌ها، طلا و پس‌انداز</span>
              <div className="tnum kpi-value mt-1.5 text-2xl font-black sm:text-3xl">
                {fmtMoney(overview.total_net_worth_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="flex items-center gap-1 rounded-xl bg-emerald-500/12 px-2.5 py-1.5 text-[11px] font-bold text-emerald-500">
              <ShieldCheck className="h-3.5 w-3.5" />
              <span className="tnum">{fmtDigits(overview.runway_months, settings.persian_digits)} ماه ذخیره</span>
            </div>
          </div>

          {/* v4.0 Personal Portfolio Allocation Strip */}
          {portfolio && portfolio.total_assets_irt > 0 && (
            <div className="surface-inset p-3 space-y-2">
              <div className="flex items-center justify-between text-[11px]">
                <span className="font-bold text-[var(--text-secondary)]">چیدمان سبد دارایی شخصی</span>
                {portfolio.due_recurring_count > 0 && (
                  <span className="tnum text-[10px] text-amber-500 font-semibold">
                    {fmtDigits(portfolio.due_recurring_count, settings.persian_digits)} قبض/قسط فعال ({fmtMoney(portfolio.due_recurring_total_irt, 'IRT', settings)})
                  </span>
                )}
              </div>
              <div className="flex h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                {portfolio.slices.map((s) => (
                  <div
                    key={s.asset_class}
                    title={`${s.label}: ${fmtDigits(s.share_pct, settings.persian_digits)}٪`}
                    style={{
                      width: `${Math.max(2, s.share_pct)}%`,
                      background:
                        s.asset_class === 'liquid'
                          ? 'var(--accent-primary)'
                          : s.asset_class === 'hedge'
                          ? '#d97706'
                          : '#0d9488',
                    }}
                  />
                ))}
              </div>
              <div className="flex flex-wrap justify-between gap-2 text-[10px] text-[var(--text-muted)]">
                {portfolio.slices.map((s) => (
                  <span key={s.asset_class} className="tnum">
                    {s.asset_class === 'liquid' ? 'نقد و کارت' : s.asset_class === 'hedge' ? 'طلا و ارز' : 'پس‌انداز'}:{' '}
                    <b className="text-[var(--text-primary)]">{fmtDigits(s.share_pct, settings.persian_digits)}٪</b>
                  </span>
                ))}
              </div>
            </div>
          )}

          {/* 3 Mini Monthly Pills */}
          <div className="grid grid-cols-3 gap-2">
            <div className="surface-inset p-2.5">
              <div className="text-[10px] text-[var(--text-muted)]">درآمد {overview.current_month_name}</div>
              <div className="tnum mt-1 truncate text-xs font-extrabold text-emerald-400">
                {fmtMoney(overview.monthly_income_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-2.5">
              <div className="text-[10px] text-[var(--text-muted)]">خرج {overview.current_month_name}</div>
              <div className="tnum mt-1 truncate text-xs font-extrabold text-rose-400">
                {fmtMoney(overview.monthly_expense_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-2.5">
              <div className="text-[10px] text-[var(--text-muted)]">پس‌انداز ماه</div>
              <div
                className={`tnum mt-1 truncate text-xs font-extrabold ${
                  overview.monthly_net_irt >= 0 ? 'text-indigo-400' : 'text-rose-400'
                }`}
              >
                {fmtMoney(overview.monthly_net_irt, 'IRT', settings, true)}
              </div>
            </div>
          </div>

          {/* 1-Tap Everyday Quick Chips */}
          <div>
            <div className="mb-2 flex items-center justify-between text-xs">
              <span className="font-bold">ثبت سریع خرج‌های روزمره (۱ کلیک)</span>
              <span className="text-[10px] text-[var(--text-muted)]">فقط مبلغ رو بزن!</span>
            </div>
            <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
              {EVERYDAY_CHIPS.map((chip) => {
                const Icon = chip.icon;
                return (
                  <button
                    key={chip.label}
                    onClick={() => openQuickAdd(chip.kind, { title: chip.title, categoryId: chip.categoryId })}
                    className={`flex items-center gap-1.5 rounded-xl border px-2.5 py-2 text-[11px] font-semibold transition hover:scale-[1.02] cursor-pointer ${chip.color}`}
                  >
                    <Icon className="h-3.5 w-3.5 shrink-0" />
                    <span className="truncate">{chip.label}</span>
                  </button>
                );
              })}
            </div>
          </div>
        </div>
      </div>

      {/* ROW 2: Jalali Monthly Spending Heatmap Calendar + Upcoming Bills & Installments */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Jalali Monthly Spending Heatmap Calendar */}
        <div className="surface-card p-5 xl:col-span-7 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2.5">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-400">
                <CalendarDays className="h-4.5 w-4.5" />
              </div>
              <div>
                <h3 className="text-sm font-bold">
                  تقویم مخارج {ps.month_name} {fmtDigits(ps.jalali_year, settings.persian_digits)}
                </h3>
                <p className="text-[11px] text-[var(--text-muted)]">
                  روی هر روز کلیک کنید تا جزئیات خرج و دخل همان روز را ببینید
                </p>
              </div>
            </div>

            <div className="flex items-center gap-2 text-[10px] text-[var(--text-muted)]">
              <span>کم</span>
              <span className="h-3 w-3 rounded bg-[var(--bg-surface-2)] border border-[var(--border-subtle)]" />
              <span className="h-3 w-3 rounded bg-emerald-500/20" />
              <span className="h-3 w-3 rounded bg-indigo-500/25" />
              <span className="h-3 w-3 rounded bg-amber-500/30" />
              <span className="h-3 w-3 rounded bg-rose-500/35" />
              <span>زیاد</span>
              <span className="mr-1 flex items-center gap-1">
                <span className="h-2 w-2 rounded-full bg-emerald-400" />
                درآمد
              </span>
            </div>
          </div>

          <div className="grid grid-cols-7 gap-2">
            {ps.daily_calendar.map((pt) => {
              const isToday = pt.day === ps.current_day;
              const isSelected = selectedDay?.day === pt.day;
              return (
                <button
                  key={pt.day}
                  type="button"
                  onClick={() => setSelectedDay(isSelected ? null : pt)}
                  title={`${pt.jalali_date} — خرج: ${fmtMoney(pt.expense_irt, 'IRT', settings)}${
                    pt.income_irt > 0 ? ` | درآمد: ${fmtMoney(pt.income_irt, 'IRT', settings)}` : ''
                  }`}
                  className={`relative flex flex-col items-center justify-center rounded-xl border py-2.5 px-1 transition hover:scale-[1.03] cursor-pointer ${heatColor(
                    pt.intensity,
                    isToday,
                    isSelected
                  )}`}
                >
                  {pt.income_irt > 0 && (
                    <span className="absolute top-1.5 left-1.5 h-1.5 w-1.5 rounded-full bg-emerald-400" />
                  )}
                  <span className="tnum text-xs font-extrabold">{fmtDigits(pt.day, settings.persian_digits)}</span>
                  <span className="tnum mt-0.5 text-[9px] text-[var(--text-muted)] truncate max-w-full">
                    {pt.expense_irt > 0
                      ? pt.expense_irt >= 1_000_000
                        ? `${fmtDigits(Number((pt.expense_irt / 1_000_000).toFixed(1)), settings.persian_digits)}م`
                        : `${fmtDigits(Math.round(pt.expense_irt / 1_000), settings.persian_digits)}ه`
                      : isToday
                      ? 'امروز'
                      : '—'}
                  </span>
                </button>
              );
            })}
          </div>

          {/* Selected Day Drawer Strip */}
          {selectedDay && (
            <div className="rounded-2xl border border-indigo-500/30 bg-indigo-500/[0.06] p-3.5 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                <div className="font-bold">
                  روز {fmtDigits(selectedDay.jalali_date, settings.persian_digits)}
                  <span className="mr-2 font-normal text-[var(--text-muted)]">
                    ({fmtDigits(selectedDay.tx_count, settings.persian_digits)} تراکنش)
                  </span>
                </div>
                <div className="flex items-center gap-3">
                  <span className="tnum text-rose-400 font-bold">
                    خرج: {fmtMoney(selectedDay.expense_irt, 'IRT', settings)}
                  </span>
                  {selectedDay.income_irt > 0 && (
                    <span className="tnum text-emerald-400 font-bold">
                      درآمد: {fmtMoney(selectedDay.income_irt, 'IRT', settings)}
                    </span>
                  )}
                </div>
              </div>
              {dayTxs.length > 0 ? (
                <div className="space-y-1.5">
                  {dayTxs.map((t) => (
                    <div
                      key={t.id}
                      onClick={() => setEditingTx(t)}
                      className="flex cursor-pointer items-center justify-between rounded-xl bg-[var(--bg-surface)] px-3 py-2 text-xs hover:bg-[var(--bg-surface-2)] transition"
                    >
                      <span className="truncate font-medium">
                        {t.title} <span className="text-[10px] text-[var(--text-muted)]">• {t.category_name}</span>
                      </span>
                      <span
                        className={`tnum font-bold ${
                          t.kind === 'income' ? 'text-emerald-400' : t.kind === 'expense' ? 'text-rose-400' : 'text-indigo-400'
                        }`}
                      >
                        {t.kind === 'income' ? '+' : t.kind === 'expense' ? '-' : ''}
                        {fmtMoney(t.amount, t.currency, settings)}
                      </span>
                    </div>
                  ))}
                </div>
              ) : (
                <div className="text-[11px] text-[var(--text-muted)]">در این روز تراکنشی ثبت نشده است.</div>
              )}
            </div>
          )}
        </div>

        {/* Upcoming Bills & Installments (1-Click Pay) */}
        <div className="surface-card flex flex-col justify-between p-5 xl:col-span-5 space-y-4">
          <div className="space-y-3">
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-sm font-bold">اقساط، اجاره و قبوض پیش‌رو</h3>
                <p className="text-[11px] text-[var(--text-muted)]">با یک کلیک پرداخت رو ثبت کن تا از حسابت کم بشه</p>
              </div>
              <button
                onClick={() => setPage('debts')}
                className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:text-indigo-300 cursor-pointer"
              >
                همه و ماشین‌حساب وام
                <ArrowLeft className="h-3.5 w-3.5" />
              </button>
            </div>

            <div className="space-y-2.5">
              {ps.upcoming_bills.length === 0 ? (
                <div className="surface-inset py-8 text-center text-xs text-[var(--text-muted)]">
                  هیچ قسط یا قبض دوره‌ای ثبت نشده است.
                </div>
              ) : (
                ps.upcoming_bills.slice(0, 5).map((b) => (
                  <div
                    key={b.id}
                    className="surface-inset flex items-center justify-between gap-3 p-3 transition hover:border-[var(--border-strong)]"
                  >
                    <div className="min-w-0">
                      <div className="truncate text-xs font-bold">{b.title}</div>
                      <div className="tnum mt-0.5 text-[11px] text-[var(--text-muted)]">
                        سررسید: {fmtDigits(b.jalali_next_due_date, settings.persian_digits)}
                        {b.account_name ? ` • ${b.account_name}` : ''}
                      </div>
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <span className="tnum text-xs font-extrabold">{fmtMoney(b.amount, b.currency, settings)}</span>
                      <button
                        disabled={payingBillId === b.id}
                        onClick={() => handlePayBill(b.id, b.title)}
                        className="flex items-center gap-1 rounded-lg bg-emerald-500/15 px-2.5 py-1.5 text-[11px] font-bold text-emerald-400 hover:bg-emerald-500 hover:text-white transition cursor-pointer disabled:opacity-50"
                      >
                        <Check className="h-3 w-3" />
                        پرداخت شد
                      </button>
                    </div>
                  </div>
                ))
              )}
            </div>
          </div>

          {/* Friendly AI Photo/SMS Import Callout */}
          <div className="rounded-2xl border border-indigo-500/25 bg-gradient-to-l from-indigo-500/[0.10] via-violet-500/[0.06] to-transparent p-4 space-y-2.5">
            <div className="flex items-center gap-2.5">
              <div className="ai-gradient flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-white">
                <Sparkles className="h-4 w-4" />
              </div>
              <div>
                <div className="text-xs font-bold">رسید خرید یا پیامک بانکی داری؟</div>
                <p className="text-[11px] text-[var(--text-secondary)]">
                  صدتا عکس پیامک، رسید کارتخوان یا فایل بانکی رو یکجا بده تا هوش مصنوعی مرتب و ثبت کنه!
                </p>
              </div>
            </div>
            <div className="flex flex-wrap gap-2">
              <button onClick={() => setPage('import')} className="btn-primary flex-1 justify-center !py-1.5 !text-[11px]">
                <Camera className="h-3.5 w-3.5" />
                آپلود عکس و فایل
              </button>
              <button onClick={() => setSmsModalOpen(true)} className="btn-ghost flex-1 justify-center !py-1.5 !text-[11px]">
                <MessageSquareText className="h-3.5 w-3.5 text-emerald-400" />
                پیست پیامک
              </button>
              <button onClick={() => setAiDrawerOpen(true)} className="btn-ghost !py-1.5 !px-3 !text-[11px]">
                <Sparkles className="h-3.5 w-3.5 text-indigo-400" />
                دستیار
              </button>
            </div>
          </div>
        </div>
      </div>

      {/* ROW 3: Savings Goals + Smart Alerts */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Savings Goals */}
        <div className="surface-card p-5 xl:col-span-8 space-y-4">
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2">
              <PiggyBank className="h-4.5 w-4.5 text-emerald-400" />
              <h3 className="text-sm font-bold">اهداف پس‌انداز من</h3>
            </div>
            <button
              onClick={() => setPage('budgets')}
              className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:text-indigo-300 cursor-pointer"
            >
              مدیریت بودجه و اهداف
              <ArrowLeft className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
            {ps.goals.slice(0, 3).map((g) => (
              <div key={g.id} className="surface-inset flex flex-col justify-between p-4 space-y-3">
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="truncate text-xs font-bold">{g.title}</span>
                    <span className="tnum text-xs font-black" style={{ color: g.color }}>
                      {fmtDigits(Math.round(g.percent_complete), settings.persian_digits)}٪
                    </span>
                  </div>
                  <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                    <div
                      className="h-full rounded-full transition-all"
                      style={{ width: `${Math.min(100, g.percent_complete)}%`, backgroundColor: g.color }}
                    />
                  </div>
                  <div className="tnum mt-2 text-[11px] text-[var(--text-secondary)]">
                    {fmtMoney(g.current_amount, g.currency, settings)} از {fmtMoney(g.target_amount, g.currency, settings)}
                  </div>
                </div>

                {g.percent_complete < 100 && (
                  <button
                    disabled={contributingGoalId === g.id}
                    onClick={() => handleQuickGoalContribute(g.id, g.title, 500_000)}
                    className="flex w-full items-center justify-center gap-1 rounded-xl border border-emerald-500/30 bg-emerald-500/10 py-1.5 text-[11px] font-bold text-emerald-400 hover:bg-emerald-500 hover:text-white transition cursor-pointer disabled:opacity-50"
                  >
                    <Plus className="h-3 w-3" />
                    ۵۰۰ هزار تومن پس‌انداز
                  </button>
                )}
              </div>
            ))}
            {ps.goals.length === 0 && (
              <div className="col-span-3 py-6 text-center text-xs text-[var(--text-muted)]">
                هنوز هدف پس‌اندازی تعریف نکرده‌اید. از بخش «بودجه و پس‌انداز» اولین هدفتان را بسازید!
              </div>
            )}
          </div>
        </div>

        {/* Plain-Language Smart Alerts */}
        <div className="surface-card p-5 xl:col-span-4 space-y-3">
          <div className="flex items-center gap-2">
            <Target className="h-4.5 w-4.5 text-amber-400" />
            <h3 className="text-sm font-bold">نکات و هشدارهای هوشمند</h3>
          </div>
          <div className="space-y-2">
            {personalAlerts.slice(0, 3).map((al) => (
              <div
                key={al.id}
                onClick={() => al.action_page && setPage(al.action_page)}
                className={`rounded-xl border p-3 text-xs transition ${
                  al.action_page ? 'cursor-pointer hover:opacity-90' : ''
                } ${
                  al.severity === 'critical'
                    ? 'border-rose-500/30 bg-rose-500/10'
                    : al.severity === 'warning'
                    ? 'border-amber-500/30 bg-amber-500/10'
                    : al.severity === 'success'
                    ? 'border-emerald-500/30 bg-emerald-500/10'
                    : 'border-indigo-500/25 bg-indigo-500/10'
                }`}
              >
                <div className="flex items-center gap-1.5 font-bold">
                  {al.severity === 'success' ? (
                    <CheckCircle2 className="h-3.5 w-3.5 text-emerald-400" />
                  ) : (
                    <AlertTriangle className="h-3.5 w-3.5 text-amber-400" />
                  )}
                  <span>{al.title}</span>
                </div>
                <p className="mt-1 text-[11px] leading-relaxed text-[var(--text-secondary)]">{al.message}</p>
              </div>
            ))}
            {personalAlerts.length === 0 && (
              <div className="surface-inset py-6 text-center text-xs text-[var(--text-muted)]">
                همه‌چیز عالی و منظم است! ✨
              </div>
            )}
          </div>
        </div>
      </div>

      {/* ROW 4: Bank Cards Strip */}
      <div>
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-bold">کارت‌ها و حساب‌های من</h3>
          <button
            onClick={() => setPage('accounts')}
            className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:text-indigo-300 cursor-pointer"
          >
            مدیریت کارت‌ها
            <ArrowLeft className="h-3.5 w-3.5" />
          </button>
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {accounts.slice(0, 4).map((acc) => (
            <BankCard key={acc.id} account={acc} settings={settings} onClick={() => setPage('accounts')} />
          ))}
        </div>
      </div>

      {/* ROW 5: Where Did My Money Go? (Donut) + Recent Everyday Transactions */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Category Breakdown Donut */}
        <div className="surface-card p-5 xl:col-span-5">
          <h3 className="text-sm font-bold">پولم این ماه کجا رفت؟</h3>
          <p className="text-[11px] text-[var(--text-muted)]">سهم هر دسته از مخارج {overview.current_month_name} ماه</p>

          {overview.expense_breakdown.length === 0 ? (
            <div className="flex h-48 items-center justify-center text-xs text-[var(--text-muted)]">
              هنوز خرجی در این ماه ثبت نشده است
            </div>
          ) : (
            <div className="mt-3 grid grid-cols-1 items-center gap-3 sm:grid-cols-2">
              <div className="h-[175px]" dir="ltr">
                <ResponsiveContainer width="100%" height="100%">
                  <PieChart>
                    <Pie
                      data={overview.expense_breakdown.slice(0, 6)}
                      dataKey="total_irt"
                      nameKey="category_name"
                      innerRadius={46}
                      outerRadius={74}
                      paddingAngle={3}
                      stroke="none"
                    >
                      {overview.expense_breakdown.slice(0, 6).map((item) => (
                        <Cell key={item.category_id} fill={item.category_color} />
                      ))}
                    </Pie>
                    <Tooltip
                      contentStyle={{
                        background: 'var(--bg-surface)',
                        border: '1px solid var(--border-strong)',
                        borderRadius: 12,
                        fontSize: 12,
                      }}
                      formatter={(val: unknown) => [fmtMoney(Number(val), 'IRT', settings), 'مبلغ']}
                    />
                  </PieChart>
                </ResponsiveContainer>
              </div>
              <div className="space-y-2">
                {overview.expense_breakdown.slice(0, 6).map((item) => (
                  <div key={item.category_id} className="flex items-center justify-between gap-2 text-xs">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ backgroundColor: item.category_color }} />
                      <span className="truncate text-[var(--text-secondary)]">{item.category_name}</span>
                    </div>
                    <span className="tnum font-bold shrink-0">{fmtDigits(item.percent, settings.persian_digits)}٪</span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        {/* Recent Transactions */}
        <div className="surface-card p-5 xl:col-span-7">
          <div className="mb-3 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold">آخرین خرج و دخل‌ها</h3>
              <p className="text-[11px] text-[var(--text-muted)]">برای ویرایش یا حذف روی هر ردیف کلیک کنید</p>
            </div>
            <button
              onClick={() => setPage('transactions')}
              className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:text-indigo-300 cursor-pointer"
            >
              همه تراکنش‌ها
              <ArrowLeft className="h-3.5 w-3.5" />
            </button>
          </div>

          <div className="divide-y divide-[var(--border-subtle)]">
            {recentTx.map((t) => (
              <div
                key={t.id}
                onClick={() => setEditingTx(t)}
                className="flex cursor-pointer items-center justify-between gap-3 py-2.5 transition hover:bg-[var(--bg-surface-2)]/40 rounded-xl px-2"
              >
                <div className="flex items-center gap-3 min-w-0">
                  <div
                    className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl"
                    style={{
                      backgroundColor:
                        t.kind === 'income'
                          ? 'rgba(16,185,129,0.14)'
                          : t.kind === 'transfer'
                          ? 'rgba(99,102,241,0.14)'
                          : `${t.category_color ?? '#f43f5e'}22`,
                      color:
                        t.kind === 'income'
                          ? '#10b981'
                          : t.kind === 'transfer'
                          ? '#818cf8'
                          : t.category_color ?? '#f43f5e',
                    }}
                  >
                    {t.kind === 'income' ? (
                      <ArrowDownLeft className="h-4 w-4" />
                    ) : t.kind === 'transfer' ? (
                      <ArrowLeftRight className="h-4 w-4" />
                    ) : (
                      <ArrowUpRight className="h-4 w-4" />
                    )}
                  </div>
                  <div className="min-w-0">
                    <div className="truncate text-xs font-bold">{t.title}</div>
                    <div className="mt-0.5 flex items-center gap-2 text-[11px] text-[var(--text-muted)]">
                      <span>{t.category_name ?? 'انتقال'}</span>
                      <span>•</span>
                      <span className="truncate">{t.account_name}</span>
                      <span>•</span>
                      <span className="tnum">{fmtDigits(t.jalali_date, settings.persian_digits)}</span>
                    </div>
                  </div>
                </div>
                <span
                  className={`tnum shrink-0 text-xs font-extrabold ${
                    t.kind === 'income' ? 'text-emerald-400' : t.kind === 'expense' ? 'text-rose-400' : 'text-indigo-400'
                  }`}
                >
                  {t.kind === 'income' ? '+' : t.kind === 'expense' ? '-' : ''}
                  {fmtMoney(t.amount, t.currency, settings)}
                </span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};
