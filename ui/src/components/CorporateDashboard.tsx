import React from 'react';
import {
  AlertTriangle,
  Building2,
  CheckCircle2,
  Landmark,
  Scale,
  ShieldCheck,
  TrendingUp,
  Users,
  Wallet,
} from 'lucide-react';
import { Area, AreaChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { useApp } from '../lib/AppContext';
import { fmtCompactToman, fmtDigits, fmtMoney } from '../lib/format';

export const CorporateDashboard: React.FC = () => {
  const { overview, insights, corporateSummary, ledgerIntegrity, settings, setPage } = useApp();

  if (!overview || !corporateSummary) {
    return <div className="py-12 text-center text-xs text-[var(--text-muted)]">در حال بارگذاری داشبورد شرکتی...</div>;
  }

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Executive CFO Header Strip (Institutional Petrol & Graphite — Zero AI Slop Orbs) */}
      <div className="surface-card p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div
              className="flex h-12 w-12 items-center justify-center rounded-xl text-white"
              style={{ background: 'var(--accent-primary)' }}
            >
              <Building2 className="h-6 w-6" />
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-black">{settings.business_name || 'نِرو شرکتی'}</h2>
                <span className="edition-pill rounded-full px-2.5 py-0.5 text-[11px] font-bold">
                  {fmtDigits(corporateSummary.jalali_today, settings.persian_digits)} ({corporateSummary.month_name})
                </span>
                {ledgerIntegrity && (
                  <button
                    onClick={() => setPage('accounting')}
                    className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold cursor-pointer ${
                      ledgerIntegrity.overall_ok
                        ? 'bg-emerald-500/15 text-emerald-500'
                        : 'bg-amber-500/15 text-amber-500'
                    }`}
                  >
                    <ShieldCheck className="h-3.5 w-3.5" />
                    تراز دوطرفه: {fmtDigits(ledgerIntegrity.score, settings.persian_digits)}/۱۰۰
                  </button>
                )}
              </div>
              <p className="mt-0.5 text-xs text-[var(--text-muted)]">
                شناسه ملی: <span className="tnum font-mono">{settings.business_national_id || '—'}</span> • کد اقتصادی:{' '}
                <span className="tnum font-mono">{settings.business_economic_code || '—'}</span>
              </p>
            </div>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <button onClick={() => setPage('payroll')} className="btn-primary !py-2 !text-xs">
              <Users className="h-3.5 w-3.5" />
              حقوق و مراکز هزینه
            </button>
            <button onClick={() => setPage('assets_petty')} className="btn-ghost !py-2 !text-xs">
              <Wallet className="h-3.5 w-3.5" style={{ color: 'var(--accent-hover)' }} />
              اموال و تنخواه
              {corporateSummary.pending_petty_vouchers_count > 0 && (
                <span className="tnum rounded-full bg-rose-600 px-1.5 py-0.5 text-[10px] font-bold text-white">
                  {fmtDigits(corporateSummary.pending_petty_vouchers_count, settings.persian_digits)}
                </span>
              )}
            </button>
            <button onClick={() => setPage('governance')} className="btn-ghost !py-2 !text-xs">
              <Landmark className="h-3.5 w-3.5" style={{ color: 'var(--accent-hover)' }} />
              استاندارد ۴۴، فصلی و بستن سال
            </button>
          </div>
        </div>
      </div>

      {/* 4 Executive KPI Cards */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <div className="surface-card p-5 space-y-2">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>خزانه، بانک‌ها و تنخواه‌گردان</span>
            <Wallet className="h-4 w-4" style={{ color: 'var(--accent-hover)' }} />
          </div>
          <div className="tnum kpi-value text-xl font-black" style={{ color: 'var(--accent-hover)' }}>
            {fmtMoney(corporateSummary.cash_and_banks_irt + corporateSummary.petty_cash_total_irt, 'IRT', settings)}
          </div>
          <div className="tnum text-[11px] text-[var(--text-secondary)]">
            بانک‌ها: {fmtCompactToman(corporateSummary.cash_and_banks_irt, settings.persian_digits)} • تنخواه:{' '}
            {fmtCompactToman(corporateSummary.petty_cash_total_irt, settings.persian_digits)}
          </div>
        </div>

        <div className="surface-card p-5 space-y-2">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>سود / زیان خالص {corporateSummary.month_name} ماه</span>
            <TrendingUp className="h-4 w-4 text-emerald-500" />
          </div>
          <div
            className={`tnum kpi-value text-xl font-black ${
              corporateSummary.monthly_net_profit_irt >= 0 ? 'text-emerald-500' : 'text-rose-500'
            }`}
          >
            {fmtMoney(corporateSummary.monthly_net_profit_irt, 'IRT', settings, true)}
          </div>
          <div className="tnum text-[11px] text-[var(--text-secondary)]">
            درآمد: {fmtCompactToman(corporateSummary.monthly_revenue_irt, settings.persian_digits)} • هزینه:{' '}
            {fmtCompactToman(corporateSummary.monthly_expenses_irt, settings.persian_digits)}
          </div>
        </div>

        <div className="surface-card p-5 space-y-2">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>حقوق و بیمه ماهانه ({fmtDigits(corporateSummary.active_employees_count, settings.persian_digits)} نفر)</span>
            <Users className="h-4 w-4" style={{ color: 'var(--accent-hover)' }} />
          </div>
          <div className="tnum kpi-value text-xl font-black text-[var(--text-primary)]">
            {fmtMoney(corporateSummary.monthly_payroll_cost_irt, 'IRT', settings)}
          </div>
          <div className="text-[11px] text-[var(--text-secondary)]">
            شامل حقوق ناخالص + ۲۳٪ بیمه سهم کارفرما
          </div>
        </div>

        <div className="surface-card p-5 space-y-2">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>ارزش دفتری اموال و دارایی ثابت</span>
            <Landmark className="h-4 w-4 text-amber-500" />
          </div>
          <div className="tnum kpi-value text-xl font-black text-amber-500">
            {fmtMoney(corporateSummary.fixed_assets_book_value_irt, 'IRT', settings)}
          </div>
          <div className="tnum text-[11px] text-[var(--text-secondary)]">
            سرمایه ثبت‌شده سهامداران: {fmtCompactToman(corporateSummary.total_shareholders_capital_irt, settings.persian_digits)}
          </div>
        </div>
      </div>

      {/* Main Analytics Row: 6-Month Cashflow Chart + Cost Center Budget Variance */}
      <div className="grid grid-cols-1 gap-5 xl:grid-cols-12">
        <div className="surface-card p-5 xl:col-span-7">
          <div className="mb-4 flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold">روند جریان درآمد و هزینه‌های ۶ ماهه شرکت</h3>
              <p className="text-[11px] text-[var(--text-muted)]">مقایسه ماه‌به‌ماه ورودی و خروجی نقدینگی (تومان)</p>
            </div>
            <button onClick={() => setPage('accounting')} className="btn-ghost !py-1 !text-xs">
              <Scale className="h-3.5 w-3.5 text-indigo-400" />
              صورت سود و زیان رسمی
            </button>
          </div>
          <div className="h-[260px] w-full" dir="ltr">
            <ResponsiveContainer width="100%" height="100%">
              <AreaChart data={overview.monthly_trend}>
                <defs>
                  <linearGradient id="corpInc" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#06b6d4" stopOpacity={0.35} />
                    <stop offset="95%" stopColor="#06b6d4" stopOpacity={0} />
                  </linearGradient>
                  <linearGradient id="corpExp" x1="0" y1="0" x2="0" y2="1">
                    <stop offset="5%" stopColor="#f43f5e" stopOpacity={0.28} />
                    <stop offset="95%" stopColor="#f43f5e" stopOpacity={0} />
                  </linearGradient>
                </defs>
                <CartesianGrid strokeDasharray="3 3" stroke="rgba(148,163,184,0.12)" />
                <XAxis dataKey="month_name" tick={{ fill: '#94a3b8', fontSize: 11 }} />
                <YAxis
                  tick={{ fill: '#94a3b8', fontSize: 11 }}
                  tickFormatter={(v) => fmtCompactToman(Number(v), settings.persian_digits)}
                />
                <Tooltip
                  contentStyle={{
                    backgroundColor: '#0f172a',
                    borderColor: 'rgba(148,163,184,0.2)',
                    borderRadius: 12,
                    fontSize: 12,
                    direction: 'rtl',
                  }}
                  formatter={(val: number, name: string) => [
                    fmtMoney(val, 'IRT', settings),
                    name === 'income_irt' ? 'درآمد' : 'هزینه',
                  ]}
                />
                <Area type="monotone" dataKey="income_irt" stroke="#06b6d4" strokeWidth={2.5} fill="url(#corpInc)" />
                <Area type="monotone" dataKey="expense_irt" stroke="#f43f5e" strokeWidth={2} fill="url(#corpExp)" />
              </AreaChart>
            </ResponsiveContainer>
          </div>
        </div>

        {/* Departmental Cost Centers Budget Utilization */}
        <div className="surface-card p-5 space-y-4 xl:col-span-5">
          <div className="flex items-center justify-between">
            <div>
              <h3 className="text-sm font-bold">بودجه و عملکرد مراکز هزینه ({corporateSummary.month_name})</h3>
              <p className="text-[11px] text-[var(--text-muted)]">هزینه عملیاتی + حقوق پرسنل هر واحد در برابر بودجه</p>
            </div>
            <button onClick={() => setPage('payroll')} className="text-xs font-bold text-cyan-400 hover:underline cursor-pointer">
              مدیریت واحدها
            </button>
          </div>
          <div className="space-y-3.5">
            {corporateSummary.cost_center_report.length === 0 ? (
              <div className="py-8 text-center text-xs text-[var(--text-muted)]">هنوز مرکز هزینه‌ای تعریف نشده است.</div>
            ) : (
              corporateSummary.cost_center_report.map((cc) => {
                const pct = Math.min(100, Math.max(0, cc.budget_utilization_percent));
                const over = cc.budget_utilization_percent >= 100;
                return (
                  <div key={cc.cost_center_id} className="space-y-1.5">
                    <div className="flex items-center justify-between text-xs">
                      <div className="flex items-center gap-2 min-w-0">
                        <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ backgroundColor: cc.color }} />
                        <span className="font-bold truncate">{cc.name}</span>
                        <span className="font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">
                          {cc.code}
                        </span>
                      </div>
                      <span className={`tnum font-bold ${over ? 'text-rose-400' : 'text-[var(--text-secondary)]'}`}>
                        {fmtDigits(cc.budget_utilization_percent, settings.persian_digits)}٪
                      </span>
                    </div>
                    <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                      <div
                        className="h-full rounded-full transition-all"
                        style={{ width: `${pct}%`, backgroundColor: over ? '#f43f5e' : cc.color }}
                      />
                    </div>
                    <div className="flex justify-between text-[11px] text-[var(--text-muted)] tnum">
                      <span>هزینه کل: {fmtCompactToman(cc.total_cost_irt, settings.persian_digits)}</span>
                      <span>بودجه: {fmtCompactToman(cc.monthly_budget_irt, settings.persian_digits)}</span>
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      </div>

      {/* Bottom Row: Receivables / Payables / VAT Summary + CFO Smart Alerts */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        <div className="surface-card p-5 space-y-3 lg:col-span-6">
          <h3 className="text-sm font-bold">خلاصه تعهدات، مطالبات و تکالیف مالیاتی</h3>
          <div className="grid grid-cols-2 gap-3 text-xs">
            <div className="surface-inset p-3.5 space-y-1">
              <div className="text-[var(--text-muted)]">مطالبات از مشتریان حقوقی</div>
              <div className="tnum text-base font-black text-emerald-400">
                {fmtMoney(corporateSummary.total_receivables_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-3.5 space-y-1">
              <div className="text-[var(--text-muted)]">بدهی‌ها، چک و حقوق پرداختنی</div>
              <div className="tnum text-base font-black text-rose-400">
                {fmtMoney(corporateSummary.total_payables_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-3.5 space-y-1">
              <div className="text-[var(--text-muted)]">خالص مالیات ارزش افزوده (VAT)</div>
              <div className="tnum text-base font-black text-amber-400">
                {fmtMoney(corporateSummary.net_vat_payable_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-3.5 space-y-1">
              <div className="text-[var(--text-muted)]">تنخواه منتظر تایید مدیر مالی</div>
              <div className="tnum text-base font-black text-indigo-400">
                {fmtMoney(corporateSummary.pending_petty_vouchers_irt, 'IRT', settings)}
              </div>
            </div>
          </div>
        </div>

        <div className="surface-card p-5 space-y-3 lg:col-span-6">
          <h3 className="text-sm font-bold">هشدارها و کارتابل مدیر مالی</h3>
          {!insights || insights.alerts.length === 0 ? (
            <div className="flex items-center gap-2 rounded-xl bg-emerald-500/10 p-4 text-xs text-emerald-400">
              <CheckCircle2 className="h-4 w-4" />
              تمام شاخص‌های مالی و کنترلی شرکت در وضعیت مطلوب قرار دارند.
            </div>
          ) : (
            <div className="space-y-2.5">
              {insights.alerts.slice(0, 4).map((al) => (
                <button
                  key={al.id}
                  onClick={() => al.action_page && setPage(al.action_page)}
                  className="flex w-full items-start gap-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] p-3 text-right transition hover:border-cyan-500/40 cursor-pointer"
                >
                  <AlertTriangle
                    className={`mt-0.5 h-4 w-4 shrink-0 ${
                      al.severity === 'critical'
                        ? 'text-rose-400'
                        : al.severity === 'warning'
                        ? 'text-amber-400'
                        : 'text-cyan-400'
                    }`}
                  />
                  <div className="min-w-0">
                    <div className="text-xs font-bold">{al.title}</div>
                    <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">{al.message}</div>
                  </div>
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
    </div>
  );
};
