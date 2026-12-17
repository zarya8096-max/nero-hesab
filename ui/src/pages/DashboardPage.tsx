import React, { useEffect, useState } from 'react';
import {
  Activity,
  AlertTriangle,
  ArrowDownLeft,
  ArrowLeft,
  ArrowLeftRight,
  ArrowUpRight,
  Bot,
  Briefcase,
  Check,
  MessageSquareText,
  ShieldCheck,
  Sparkles,
  TrendingDown,
  TrendingUp,
  Wallet,
  X,
} from 'lucide-react';
import {
  Area,
  AreaChart,
  Cell,
  Pie,
  PieChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { BankCard } from '../components/BankCard';
import { PersonalDashboard } from '../components/PersonalDashboard';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtCompactToman, fmtDigits, fmtMoney } from '../lib/format';
import type { Transaction } from '../lib/types';

export const DashboardPage: React.FC = () => {
  const {
    overview,
    insights,
    isPersonalMode,
    accounts,
    projects,
    proposals,
    settings,
    setPage,
    openQuickAdd,
    setSmsModalOpen,
    setEditingTx,
    refreshAll,
    refreshTrigger,
    pushToast,
    setAiDrawerOpen,
  } = useApp();

  const [recentTx, setRecentTx] = useState<Transaction[]>([]);
  const [busyProposalId, setBusyProposalId] = useState<string | null>(null);

  useEffect(() => {
    if (!isPersonalMode) {
      api.listTransactions({ limit: 7 }).then(setRecentTx).catch(() => {});
    }
  }, [refreshTrigger, isPersonalMode]);

  if (isPersonalMode) {
    return <PersonalDashboard />;
  }

  const pendingProposals = proposals.filter((p) => p.status === 'pending');

  const handleProposal = async (id: string, approve: boolean) => {
    setBusyProposalId(id);
    try {
      if (approve) {
        await api.approveProposal(id);
        pushToast('پیشنهاد تایید و اجرا شد', 'موجودی و دفتر با موفقیت بروزرسانی شدند', 'success');
      } else {
        await api.rejectProposal(id);
        pushToast('پیشنهاد رد شد', 'هیچ تغییری در حساب‌ها اعمال نشد', 'info');
      }
      await refreshAll();
    } catch (e) {
      pushToast('خطا', e instanceof Error ? e.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setBusyProposalId(null);
    }
  };

  if (!overview) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-[var(--text-muted)]">
        در حال بارگذاری اطلاعات مالی...
      </div>
    );
  }

  const liquidPct =
    overview.total_net_worth_irt > 0
      ? Math.round((overview.liquid_irt / overview.total_net_worth_irt) * 100)
      : 100;
  const fxPct = Math.max(0, 100 - liquidPct);

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Pending Agent Proposals Banner (Human-in-the-Loop Spotlight!) */}
      {pendingProposals.length > 0 && (
        <div className="ai-glow-border rounded-2xl bg-gradient-to-l from-indigo-500/[0.12] via-violet-500/[0.08] to-[var(--bg-surface)] p-4">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-3">
              <div className="ai-gradient flex h-10 w-10 shrink-0 items-center justify-center rounded-xl text-white shadow-lg shadow-indigo-500/30">
                <Bot className="h-5 w-5" />
              </div>
              <div>
                <div className="flex items-center gap-2 text-sm font-bold">
                  <span>صندوق تایید ایجنت هوشمند</span>
                  <span className="tnum rounded-full bg-indigo-500 px-2 py-0.5 text-[11px] font-bold text-white">
                    {fmtDigits(pendingProposals.length, settings.persian_digits)} پیشنهاد جدید
                  </span>
                </div>
                <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                  {pendingProposals[0].agent_name}: {pendingProposals[0].summary_fa}
                </p>
              </div>
            </div>
            <div className="flex items-center gap-2">
              <button
                disabled={busyProposalId === pendingProposals[0].id}
                onClick={() => handleProposal(pendingProposals[0].id, true)}
                className="flex items-center gap-1.5 rounded-xl bg-emerald-500 px-3.5 py-2 text-xs font-bold text-white hover:bg-emerald-400 transition cursor-pointer disabled:opacity-50"
              >
                <Check className="h-3.5 w-3.5" />
                تایید و اجرا
              </button>
              <button
                disabled={busyProposalId === pendingProposals[0].id}
                onClick={() => handleProposal(pendingProposals[0].id, false)}
                className="btn-ghost !py-2 !text-xs text-rose-400"
              >
                <X className="h-3.5 w-3.5" />
                رد
              </button>
              {pendingProposals.length > 1 && (
                <button onClick={() => setPage('agents')} className="btn-ghost !py-2 !text-xs">
                  مشاهده همه ({fmtDigits(pendingProposals.length, settings.persian_digits)})
                </button>
              )}
            </div>
          </div>
        </div>
      )}

      {/* Hero Row: Net Worth + 4 KPI Cards */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Hero Net Worth Card */}
        <div
          style={{
            background:
              settings.theme === 'light'
                ? 'linear-gradient(135deg, #1e1b4b 0%, #312e81 55%, #0f172a 100%)'
                : 'linear-gradient(135deg, #171c36 0%, #13192b 55%, #0e1320 100%)',
          }}
          className="relative overflow-hidden rounded-2xl border border-indigo-500/25 p-6 text-white shadow-2xl xl:col-span-5 flex flex-col justify-between"
        >
          <div className="pointer-events-none absolute -top-16 -left-16 h-48 w-48 rounded-full bg-indigo-500/25 blur-3xl" />
          <div className="pointer-events-none absolute -bottom-16 -right-12 h-44 w-44 rounded-full bg-emerald-500/15 blur-3xl" />

          <div className="relative z-10 flex items-start justify-between gap-2">
            <div>
              <span className="text-xs font-medium text-indigo-200/80">مجموع خالص دارایی (تمام حساب‌ها و ارزها)</span>
              <div className="tnum mt-2 text-3xl font-black tracking-tight sm:text-4xl">
                {fmtMoney(overview.total_net_worth_irt, 'IRT', settings)}
              </div>
              <div className="tnum mt-1.5 flex items-center gap-2 text-xs text-indigo-200/80">
                <span>معادل {fmtMoney(overview.total_net_worth_usd, 'USD', settings)}</span>
                <span>•</span>
                <span>نرخ دلار: {fmtMoney(overview.usd_rate_irt, 'IRT', settings)}</span>
              </div>
            </div>
            <div className="flex items-center gap-1.5 rounded-xl bg-white/10 px-2.5 py-1.5 text-[11px] font-semibold backdrop-blur-md">
              <ShieldCheck className="h-3.5 w-3.5 text-emerald-400" />
              <span className="tnum">باند مالی: {fmtDigits(overview.runway_months, settings.persian_digits)} ماه</span>
            </div>
          </div>

          {/* Asset Split Bar */}
          <div className="relative z-10 mt-6 space-y-2">
            <div className="flex justify-between text-[11px] text-indigo-100/80">
              <span className="tnum">ریالی و بانکی ({fmtDigits(liquidPct, settings.persian_digits)}٪)</span>
              <span className="tnum">ارزی و رمزارز ({fmtDigits(fxPct, settings.persian_digits)}٪)</span>
            </div>
            <div className="flex h-2 w-full overflow-hidden rounded-full bg-white/10">
              <div className="bg-emerald-400 transition-all duration-500" style={{ width: `${liquidPct}%` }} />
              <div className="bg-violet-400 transition-all duration-500" style={{ width: `${fxPct}%` }} />
            </div>
          </div>

          {/* Quick Actions */}
          <div className="relative z-10 mt-6 flex flex-wrap gap-2">
            <button
              onClick={() => openQuickAdd('expense')}
              className="flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-white/12 px-3 py-2 text-xs font-semibold text-white hover:bg-white/20 transition cursor-pointer"
            >
              <ArrowUpRight className="h-3.5 w-3.5 text-rose-300" />
              ثبت هزینه
            </button>
            <button
              onClick={() => openQuickAdd('income')}
              className="flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-white/12 px-3 py-2 text-xs font-semibold text-white hover:bg-white/20 transition cursor-pointer"
            >
              <ArrowDownLeft className="h-3.5 w-3.5 text-emerald-300" />
              ثبت درآمد
            </button>
            <button
              onClick={() => openQuickAdd('transfer')}
              className="flex flex-1 items-center justify-center gap-1.5 rounded-xl bg-white/12 px-3 py-2 text-xs font-semibold text-white hover:bg-white/20 transition cursor-pointer"
            >
              <ArrowLeftRight className="h-3.5 w-3.5 text-indigo-300" />
              انتقال
            </button>
          </div>
        </div>

        {/* 4 Monthly & Freelance KPI Cards */}
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:col-span-7">
          <div className="surface-card surface-card-hover p-5 flex flex-col justify-between">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-[var(--text-secondary)]">درآمد {overview.current_month_name} ماه</span>
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400">
                <TrendingUp className="h-4.5 w-4.5" />
              </div>
            </div>
            <div className="mt-4">
              <div className="tnum text-2xl font-extrabold text-emerald-400">
                {fmtMoney(overview.monthly_income_irt, 'IRT', settings)}
              </div>
              <div className="mt-1 text-[11px] text-[var(--text-muted)]">شامل پروژه‌های فریلنسری و درآمدهای ارزی</div>
            </div>
          </div>

          <div className="surface-card surface-card-hover p-5 flex flex-col justify-between">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-[var(--text-secondary)]">هزینه {overview.current_month_name} ماه</span>
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-rose-500/15 text-rose-400">
                <TrendingDown className="h-4.5 w-4.5" />
              </div>
            </div>
            <div className="mt-4">
              <div className="tnum text-2xl font-extrabold text-rose-400">
                {fmtMoney(overview.monthly_expense_irt, 'IRT', settings)}
              </div>
              <div className="mt-1 text-[11px] text-[var(--text-muted)]">
                بیشترین سهم:{' '}
                {overview.expense_breakdown[0]?.category_name ?? '—'}
              </div>
            </div>
          </div>

          <div className="surface-card surface-card-hover p-5 flex flex-col justify-between">
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-[var(--text-secondary)]">تراز خالص و پس‌انداز ماه</span>
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-400">
                <Wallet className="h-4.5 w-4.5" />
              </div>
            </div>
            <div className="mt-4">
              <div
                className={`tnum text-2xl font-extrabold ${
                  overview.monthly_net_irt >= 0 ? 'text-[var(--text-primary)]' : 'text-rose-400'
                }`}
              >
                {fmtMoney(overview.monthly_net_irt, 'IRT', settings, true)}
              </div>
              <div className="tnum mt-1 text-[11px] text-emerald-400 font-semibold">
                نرخ پس‌انداز: {fmtDigits(overview.savings_rate_percent, settings.persian_digits)}٪ از درآمد ماه
              </div>
            </div>
          </div>

          <div
            onClick={() => setPage('freelance')}
            className="surface-card surface-card-hover p-5 flex flex-col justify-between cursor-pointer"
          >
            <div className="flex items-center justify-between">
              <span className="text-xs font-medium text-[var(--text-secondary)]">مطالبات باز فریلنسری</span>
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
                <Briefcase className="h-4.5 w-4.5" />
              </div>
            </div>
            <div className="mt-4">
              <div className="tnum text-2xl font-extrabold text-amber-400">
                {fmtMoney(overview.freelance_outstanding_irt, 'IRT', settings)}
              </div>
              <div className="tnum mt-1 text-[11px] text-[var(--text-muted)]">
                {fmtDigits(overview.active_projects_count, settings.persian_digits)} پروژه فعال • طلب شخصی:{' '}
                {fmtMoney(overview.total_receivables_irt, 'IRT', settings)}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* Charts Row */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        {/* Cashflow Trend */}
        <div className="surface-card p-5 xl:col-span-8">
          <div className="mb-4 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold">روند جریان نقدی (۶ ماه اخیر شمسی)</h3>
              <p className="text-[11px] text-[var(--text-muted)]">مقایسه درآمد ماهانه در برابر هزینه‌ها به تومان</p>
            </div>
            <div className="flex items-center gap-4 text-[11px]">
              <span className="flex items-center gap-1.5 text-[var(--text-secondary)]">
                <span className="h-2.5 w-2.5 rounded-full bg-emerald-400" /> درآمد
              </span>
              <span className="flex items-center gap-1.5 text-[var(--text-secondary)]">
                <span className="h-2.5 w-2.5 rounded-full bg-rose-400" /> هزینه
              </span>
            </div>
          </div>
          <div className="h-[250px] w-full" dir="ltr">
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={overview.monthly_trend} margin={{ top: 10, right: 12, left: 0, bottom: 0 }}>
                <defs>
                  <linearGradient id="incGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#10b981" stopOpacity={0.35} />
                    <stop offset="95%" stopColor="#10b981" stopOpacity={0.0} />
                  </linearGradient>
                  <linearGradient id="expGrad" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#f43f5e" stopOpacity={0.3} />
                    <stop offset="95%" stopColor="#f43f5e" stopOpacity={0.0} />
                  </linearGradient>
                </defs>
                <XAxis
                  dataKey="month_name"
                  stroke="#64748b"
                  fontSize={11}
                  tickLine={false}
                  axisLine={false}
                />
                <YAxis
                  stroke="#64748b"
                  fontSize={11}
                  tickLine={false}
                  axisLine={false}
                  tickFormatter={(v) => fmtCompactToman(Number(v), settings.persian_digits)}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: 'var(--bg-surface)',
                    border: '1px solid var(--border-strong)',
                    borderRadius: 12,
                    fontSize: 12,
                    direction: 'rtl',
                    textAlign: 'right',
                  }}
                  formatter={(value: number, name: string) => [
                    fmtMoney(value, 'IRT', settings),
                    name === 'income_irt' ? 'درآمد' : 'هزینه',
                  ]}
                />
                <Area
                  type="monotone"
                  dataKey="income_irt"
                  stroke="#10b981"
                  strokeWidth={2.5}
                  fill="url(#incGrad)"
                />
                <Area
                  type="monotone"
                  dataKey="expense_irt"
                  stroke="#f43f5e"
                  strokeWidth={2.5}
                  fill="url(#expGrad)"
                />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </div>

        {/* Expense Breakdown Donut */}
        <div className="surface-card p-5 xl:col-span-4 flex flex-col">
          <div className="mb-2 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold">تفکیک هزینه‌های {overview.current_month_name}</h3>
              <p className="text-[11px] text-[var(--text-muted)]">سهم هر دسته‌بندی از مخارج ماه</p>
            </div>
            <button onClick={() => setPage('budgets')} className="text-xs font-semibold text-indigo-400 hover:underline cursor-pointer">
              بودجه‌ها
            </button>
          </div>

          {overview.expense_breakdown.length > 0 ? (
            <>
              <div className="h-[165px] w-full" dir="ltr">
                <ResponsiveContainer width="100%" height="100%">
                  <PieChart>
                    <Pie
                      data={overview.expense_breakdown}
                      dataKey="total_irt"
                      nameKey="category_name"
                      cx="50%"
                      cy="50%"
                      innerRadius={48}
                      outerRadius={72}
                      paddingAngle={3}
                    >
                      {overview.expense_breakdown.map((entry) => (
                        <Cell key={entry.category_id} fill={entry.category_color} stroke="none" />
                      ))}
                    </Pie>
                    <Tooltip
                      contentStyle={{
                        backgroundColor: 'var(--bg-surface)',
                        border: '1px solid var(--border-strong)',
                        borderRadius: 12,
                        fontSize: 12,
                        direction: 'rtl',
                      }}
                      formatter={(val: number) => fmtMoney(val, 'IRT', settings)}
                    />
                  </PieChart>
                </ResponsiveContainer>
              </div>
              <div className="mt-2 space-y-2 flex-1 overflow-y-auto">
                {overview.expense_breakdown.slice(0, 5).map((item) => (
                  <div key={item.category_id} className="flex items-center justify-between text-xs">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ backgroundColor: item.category_color }} />
                      <span className="truncate text-[var(--text-secondary)]">{item.category_name}</span>
                    </div>
                    <div className="tnum flex items-center gap-2 shrink-0">
                      <span className="font-bold">{fmtMoney(item.total_irt, 'IRT', settings)}</span>
                      <span className="text-[11px] text-[var(--text-muted)]">
                        ({fmtDigits(item.percent, settings.persian_digits)}٪)
                      </span>
                    </div>
                  </div>
                ))}
              </div>
            </>
          ) : (
            <div className="flex flex-1 items-center justify-center text-xs text-[var(--text-muted)]">
              هنوز هزینه‌ای در این ماه ثبت نشده است.
            </div>
          )}
        </div>
      </div>

      {/* Financial Health Score & Smart Persian Alerts Strip */}
      {insights && (
        <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
          <div className="surface-card p-5 flex items-center gap-5 xl:col-span-4">
            {/* Radial Health Gauge */}
            <div className="relative h-24 w-24 shrink-0">
              <svg className="h-24 w-24 -rotate-90" viewBox="0 0 100 100">
                <circle cx="50" cy="50" r="42" fill="none" stroke="var(--bg-surface-2)" strokeWidth="9" />
                <circle
                  cx="50"
                  cy="50"
                  r="42"
                  fill="none"
                  stroke={insights.health_score >= 75 ? '#10b981' : insights.health_score >= 50 ? '#f59e0b' : '#f43f5e'}
                  strokeWidth="9"
                  strokeLinecap="round"
                  strokeDasharray={264}
                  strokeDashoffset={264 - (264 * insights.health_score) / 100}
                  className="transition-all duration-700"
                />
              </svg>
              <div className="absolute inset-0 flex flex-col items-center justify-center">
                <span className="tnum text-2xl font-black">{fmtDigits(insights.health_score, settings.persian_digits)}</span>
                <span className="text-[10px] text-[var(--text-muted)]">از ۱۰۰</span>
              </div>
            </div>
            <div className="min-w-0 flex-1 space-y-2">
              <div className="flex items-center gap-2">
                <Activity className="h-4 w-4 text-emerald-400" />
                <span className="text-xs font-bold">امتیاز سلامت مالی:</span>
                <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[11px] font-bold text-emerald-400">
                  {insights.health_grade}
                </span>
              </div>
              <div className="grid grid-cols-2 gap-1.5 text-[11px] text-[var(--text-secondary)]">
                <span className="tnum">پس‌انداز: <b>{fmtDigits(insights.breakdown.savings_score, settings.persian_digits)}</b>/۲۵</span>
                <span className="tnum">باند مالی: <b>{fmtDigits(insights.breakdown.runway_score, settings.persian_digits)}</b>/۲۵</span>
                <span className="tnum">انضباط بودجه: <b>{fmtDigits(insights.breakdown.budget_score, settings.persian_digits)}</b>/۲۵</span>
                <span className="tnum">فریلنسری: <b>{fmtDigits(insights.breakdown.freelance_score, settings.persian_digits)}</b>/۲۵</span>
              </div>
            </div>
          </div>

          {/* Actionable Smart Insights */}
          <div className="surface-card p-5 xl:col-span-8 flex flex-col justify-between gap-3">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2 text-xs font-bold">
                <Sparkles className="h-4 w-4 text-indigo-400" />
                <span>هوش تحلیلی زنده و یادآورهای مهم</span>
              </div>
              <button
                onClick={() => setSmsModalOpen(true)}
                className="flex items-center gap-1.5 rounded-lg bg-emerald-500/12 px-2.5 py-1 text-[11px] font-semibold text-emerald-400 hover:bg-emerald-500/20 cursor-pointer"
              >
                <MessageSquareText className="h-3.5 w-3.5" />
                ورود سریع پیامک بانکی
              </button>
            </div>
            <div className="grid grid-cols-1 gap-2.5 md:grid-cols-2">
              {insights.alerts.slice(0, 4).map((al) => (
                <button
                  key={al.id}
                  onClick={() => al.action_page && setPage(al.action_page)}
                  className="surface-inset flex items-start gap-2.5 p-3 text-right transition hover:border-indigo-500/40 cursor-pointer"
                >
                  <AlertTriangle
                    className={`mt-0.5 h-4 w-4 shrink-0 ${
                      al.severity === 'critical'
                        ? 'text-rose-400'
                        : al.severity === 'warning'
                          ? 'text-amber-400'
                          : al.severity === 'success'
                            ? 'text-emerald-400'
                            : 'text-indigo-400'
                    }`}
                  />
                  <div className="min-w-0">
                    <div className="truncate text-xs font-bold">{al.title}</div>
                    <div className="mt-0.5 line-clamp-1 text-[11px] text-[var(--text-muted)]">{al.message}</div>
                  </div>
                </button>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* Horizontal Bank Cards Strip */}
      <div>
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-bold">کارت‌های بانکی و کیف‌پول‌ها</h3>
          <button
            onClick={() => setPage('accounts')}
            className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:underline cursor-pointer"
          >
            مدیریت همه حساب‌ها
            <ArrowLeft className="h-3.5 w-3.5" />
          </button>
        </div>
        <div className="flex gap-3.5 overflow-x-auto pb-2">
          {accounts.map((acc) => (
            <BankCard key={acc.id} account={acc} settings={settings} compact onClick={() => setPage('accounts')} />
          ))}
        </div>
      </div>

      {/* Bottom Row: Recent Transactions + Active Freelance Projects */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="surface-card p-5 xl:col-span-7">
          <div className="mb-4 flex items-center justify-between">
            <h3 className="text-sm font-bold">آخرین تراکنش‌ها</h3>
            <button
              onClick={() => setPage('transactions')}
              className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:underline cursor-pointer"
            >
              مشاهده دفتر کامل
              <ArrowLeft className="h-3.5 w-3.5" />
            </button>
          </div>
          <div className="divide-y divide-[var(--border-subtle)]">
            {recentTx.map((t) => (
              <div
                key={t.id}
                onClick={() => setEditingTx(t)}
                className="flex cursor-pointer items-center justify-between gap-3 rounded-xl px-2 py-3 first:pt-1 last:pb-1 transition hover:bg-[var(--bg-surface-2)]/50"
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
                            : `${t.category_color || '#f43f5e'}22`,
                    }}
                  >
                    {t.kind === 'income' ? (
                      <ArrowDownLeft className="h-4 w-4 text-emerald-400" />
                    ) : t.kind === 'transfer' ? (
                      <ArrowLeftRight className="h-4 w-4 text-indigo-400" />
                    ) : (
                      <ArrowUpRight className="h-4 w-4" style={{ color: t.category_color || '#f43f5e' }} />
                    )}
                  </div>
                  <div className="min-w-0">
                    <div className="flex items-center gap-2">
                      <span className="truncate text-xs font-semibold">{t.title}</span>
                      {t.source !== 'human_ui' && (
                        <span className="shrink-0 rounded-md bg-indigo-500/15 px-1.5 py-0.5 text-[10px] font-semibold text-indigo-400">
                          {t.source === 'mcp_agent' ? 'MCP' : t.source === 'ai_copilot' ? 'AI' : t.source}
                        </span>
                      )}
                    </div>
                    <div className="tnum mt-0.5 text-[11px] text-[var(--text-muted)]">
                      {t.account_name} • {t.category_name || 'انتقال'} • {fmtDigits(t.jalali_date, settings.persian_digits)}
                    </div>
                  </div>
                </div>
                <div
                  className={`tnum shrink-0 text-xs font-extrabold ${
                    t.kind === 'income'
                      ? 'text-emerald-400'
                      : t.kind === 'transfer'
                        ? 'text-indigo-400'
                        : 'text-[var(--text-primary)]'
                  }`}
                >
                  {t.kind === 'income' ? '+' : t.kind === 'expense' ? '-' : ''}
                  {fmtMoney(t.amount, t.currency, settings)}
                </div>
              </div>
            ))}
          </div>
        </div>

        {/* Active Projects + AI Insight CTA */}
        <div className="flex flex-col gap-4 xl:col-span-5">
          <div className="surface-card p-5 flex-1">
            <div className="mb-4 flex items-center justify-between">
              <h3 className="text-sm font-bold">پروژه‌های فعال فریلنسری</h3>
              <button
                onClick={() => setPage('freelance')}
                className="flex items-center gap-1 text-xs font-semibold text-indigo-400 hover:underline cursor-pointer"
              >
                استودیو فریلنسری
                <ArrowLeft className="h-3.5 w-3.5" />
              </button>
            </div>
            <div className="space-y-3.5">
              {projects
                .filter((p) => p.status !== 'completed')
                .slice(0, 3)
                .map((p) => (
                  <div key={p.id} className="surface-inset p-3.5">
                    <div className="flex items-center justify-between gap-2">
                      <div className="truncate text-xs font-bold">{p.title}</div>
                      <span className="tnum text-xs font-bold text-indigo-400">
                        {fmtDigits(p.progress, settings.persian_digits)}٪
                      </span>
                    </div>
                    <div className="mt-1 flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                      <span>{p.client_name}</span>
                      <span className="tnum">مانده: {fmtMoney(p.remaining_amount, p.currency, settings)}</span>
                    </div>
                    <div className="mt-2.5 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                      <div
                        className="ai-gradient h-full rounded-full transition-all duration-500"
                        style={{ width: `${p.progress}%` }}
                      />
                    </div>
                  </div>
                ))}
            </div>
          </div>

          <button
            onClick={() => setAiDrawerOpen(true)}
            className="ai-glow-border flex items-center justify-between rounded-2xl bg-[var(--bg-surface)] p-4 text-right transition hover:scale-[1.01] cursor-pointer"
          >
            <div className="flex items-center gap-3">
              <div className="ai-gradient flex h-10 w-10 items-center justify-center rounded-xl text-white">
                <Sparkles className="h-5 w-5" />
              </div>
              <div>
                <div className="text-xs font-bold">از دستیار هوشمند تحلیل مالی بخواهید</div>
                <div className="text-[11px] text-[var(--text-muted)]">
                  پشتیبانی بومی از Ollama، مدل‌های متن‌باز و ابزارهای زنده حسابداری
                </div>
              </div>
            </div>
            <ArrowLeft className="h-4 w-4 text-indigo-400" />
          </button>
        </div>
      </div>
    </div>
  );
};
