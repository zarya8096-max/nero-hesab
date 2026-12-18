import React, { useEffect, useState } from 'react';
import { Download, FileJson, Printer, ShieldCheck, Sliders, Sparkles, TrendingUp } from 'lucide-react';
import {
  Area,
  AreaChart,
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from 'recharts';
import { api, downloadFromApi } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_FREELANCE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { fmtCompactToman, fmtDigits, fmtMoney } from '../lib/format';
import type { CashflowForecast, DetectedRecurringPattern } from '../lib/types';

export const ReportsPage: React.FC = () => {
  const { overview, accounts, clients, monthComparison, cheques, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [simMonths, setSimMonths] = useState(6);
  const [extraIncomeM, setExtraIncomeM] = useState(0); // in Millions of Toman
  const [expCutPct, setExpCutPct] = useState(0);
  const [includeInvoices, setIncludeInvoices] = useState(IS_FREELANCE_APP);
  const [forecast, setForecast] = useState<CashflowForecast | null>(null);
  const [patterns, setPatterns] = useState<DetectedRecurringPattern[]>([]);

  useEffect(() => {
    api.detectRecurringPatterns().then(setPatterns).catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    const timer = setTimeout(() => {
      api
        .forecast({
          months: simMonths,
          extra_monthly_income_irt: extraIncomeM * 1_000_000,
          expense_reduction_percent: expCutPct,
          include_open_invoices: includeInvoices,
        })
        .then(setForecast)
        .catch(() => {});
    }, 120);
    return () => clearTimeout(timer);
  }, [simMonths, extraIncomeM, expCutPct, includeInvoices, refreshTrigger]);

  if (!overview) return null;

  const downloadJson = async () => {
    const data = await api.exportJson();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `${APP_META.mcpServerName}-backup-${overview.current_jalali_date.replace(/\//g, '-')}.json`;
    a.click();
    URL.revokeObjectURL(url);
    pushToast('فایل پشتیبان JSON دانلود شد', `پشتیبان کامل ${APP_META.nameFa} آماده ذخیره و بازیابی است`, 'success');
  };

  const total6mIncome = overview.monthly_trend.reduce((s, m) => s + m.income_irt, 0);
  const total6mExpense = overview.monthly_trend.reduce((s, m) => s + m.expense_irt, 0);
  const total6mNet = total6mIncome - total6mExpense;

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Export Toolbar */}
      <div className="no-print surface-card flex flex-wrap items-center justify-between gap-4 p-4">
        <div>
          <h2 className="text-sm font-bold">گزارش جامع و شبیه‌ساز آینده مالی</h2>
          <p className="text-xs text-[var(--text-muted)]">
            تاریخ گزارش: {fmtDigits(overview.current_jalali_date, settings.persian_digits)} ({overview.current_month_name})
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            onClick={async () => {
              try {
                await downloadFromApi('/api/v1/export/csv', `${APP_META.mcpServerName}-transactions.csv`);
                pushToast('خروجی اکسل CSV دانلود شد', '', 'success');
              } catch (err) {
                pushToast('خطا در دانلود CSV', err instanceof Error ? err.message : 'نامشخص', 'error');
              }
            }}
            className="btn-ghost !text-xs"
          >
            <Download className="h-4 w-4 text-emerald-400" />
            خروجی اکسل (CSV)
          </button>
          <button onClick={downloadJson} className="btn-ghost !text-xs">
            <FileJson className="h-4 w-4 text-indigo-400" />
            پشتیبان JSON
          </button>
          <button onClick={() => window.print()} className="btn-primary !text-xs">
            <Printer className="h-4 w-4" />
            چاپ / ذخیره PDF
          </button>
        </div>
      </div>

      {/* 6-Month Executive Summary */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
        <div className="surface-card p-5">
          <div className="text-xs text-[var(--text-muted)]">مجموع درآمد ۶ ماه اخیر</div>
          <div className="tnum mt-2 text-xl font-black text-emerald-400">{fmtMoney(total6mIncome, 'IRT', settings)}</div>
        </div>
        <div className="surface-card p-5">
          <div className="text-xs text-[var(--text-muted)]">مجموع هزینه ۶ ماه اخیر</div>
          <div className="tnum mt-2 text-xl font-black text-rose-400">{fmtMoney(total6mExpense, 'IRT', settings)}</div>
        </div>
        <div className="surface-card p-5">
          <div className="text-xs text-[var(--text-muted)]">سود خالص ۶ ماهه</div>
          <div className="tnum mt-2 text-xl font-black text-indigo-400">{fmtMoney(total6mNet, 'IRT', settings, true)}</div>
        </div>
        <div className="surface-card p-5">
          <div className="flex items-center gap-1.5 text-xs text-[var(--text-muted)]">
            <ShieldCheck className="h-4 w-4 text-emerald-400" />
            باند مالی (Financial Runway)
          </div>
          <div className="tnum mt-2 text-xl font-black">
            {fmtDigits(overview.runway_months, settings.persian_digits)} ماه
          </div>
        </div>
      </div>

      {/* Interactive Cashflow Forecast Simulator! */}
      <div className="surface-card ai-glow-border p-5 space-y-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <Sliders className="h-4.5 w-4.5" />
            </div>
            <div>
              <h3 className="text-sm font-bold">شبیه‌ساز هوشمند دارایی و جریان نقدی آینده</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                {IS_PERSONAL_APP
                  ? 'سناریو بسازید: با افزایش درآمد ماهانه یا صرفه‌جویی، پس‌انداز شما تا چند ماه دیگر به کجا می‌رسد؟'
                  : IS_BUSINESS_APP
                  ? 'سناریو بسازید: با رشد فروش فروشگاه یا بهینه‌سازی هزینه‌های جاری، نقدینگی تا چند ماه آینده چگونه خواهد بود؟'
                  : IS_CORPORATE_APP
                  ? 'سناریو بسازید: با رشد قراردادهای شرکت یا کاهش هزینه‌های عملیاتی، وضعیت خزانه در ماه‌های آینده چگونه خواهد بود؟'
                  : 'سناریو بسازید: با افزایش پروژه فریلنسری یا کاهش هزینه، دارایی شما تا چند ماه دیگر به کجا می‌رسد؟'}
              </p>
            </div>
          </div>
          {forecast && (
            <div className="rounded-xl bg-indigo-500/12 border border-indigo-500/25 px-4 py-2 text-left">
              <div className="text-[10px] text-indigo-300">
                دارایی پیش‌بینی‌شده پس از {fmtDigits(simMonths, settings.persian_digits)} ماه
              </div>
              <div className="tnum text-base font-black text-indigo-400">
                {fmtMoney(forecast.ending_net_worth_irt, 'IRT', settings)}
              </div>
            </div>
          )}
        </div>

        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          {/* Interactive Controls */}
          <div className="space-y-4 rounded-2xl bg-[var(--bg-surface-2)] p-4 lg:col-span-4">
            <div>
              <div className="mb-1.5 flex justify-between text-xs">
                <span className="text-[var(--text-secondary)]">افق پیش‌بینی</span>
                <span className="tnum font-bold text-indigo-400">{fmtDigits(simMonths, settings.persian_digits)} ماه آینده</span>
              </div>
              <input
                type="range"
                min={3}
                max={12}
                value={simMonths}
                onChange={(e) => setSimMonths(Number(e.target.value))}
                className="w-full accent-indigo-500 cursor-pointer"
              />
            </div>

            <div>
              <div className="mb-1.5 flex justify-between text-xs">
                <span className="text-[var(--text-secondary)]">
                  {IS_PERSONAL_APP
                    ? 'درآمد اضافه ماهانه (پاداش / شغل دوم)'
                    : IS_BUSINESS_APP
                    ? 'رشد فروش ماهانه فروشگاه (تومان)'
                    : IS_CORPORATE_APP
                    ? 'درآمد قرارداد جدید ماهانه (تومان)'
                    : 'درآمد فریلنسری اضافه (ماهانه)'}
                </span>
                <span className="tnum font-bold text-emerald-400">
                  +{fmtDigits(extraIncomeM, settings.persian_digits)} میلیون تومان
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={80}
                step={5}
                value={extraIncomeM}
                onChange={(e) => setExtraIncomeM(Number(e.target.value))}
                className="w-full accent-emerald-500 cursor-pointer"
              />
            </div>

            <div>
              <div className="mb-1.5 flex justify-between text-xs">
                <span className="text-[var(--text-secondary)]">کاهش هزینه‌های ماهانه</span>
                <span className="tnum font-bold text-amber-400">
                  {fmtDigits(expCutPct, settings.persian_digits)}٪ صرفه‌جویی
                </span>
              </div>
              <input
                type="range"
                min={0}
                max={50}
                step={5}
                value={expCutPct}
                onChange={(e) => setExpCutPct(Number(e.target.value))}
                className="w-full accent-amber-500 cursor-pointer"
              />
            </div>

            {IS_FREELANCE_APP && (
              <label className="flex items-center gap-2 text-xs text-[var(--text-secondary)] cursor-pointer pt-1">
                <input
                  type="checkbox"
                  checked={includeInvoices}
                  onChange={(e) => setIncludeInvoices(e.target.checked)}
                  className="accent-indigo-500"
                />
                لحاظ کردن وصول مطالبات فاکتورهای باز در ماه آینده
              </label>
            )}

            {forecast && (
              <div className="border-t border-[var(--border-subtle)] pt-3 text-xs space-y-1">
                <div className="flex justify-between">
                  <span className="text-[var(--text-muted)]">جمع پس‌انداز جدید:</span>
                  <span className="tnum font-bold text-emerald-400">
                    {fmtMoney(forecast.total_projected_savings_irt, 'IRT', settings, true)}
                  </span>
                </div>
              </div>
            )}
          </div>

          {/* Forecast Curve */}
          <div className="h-[250px] lg:col-span-8" dir="ltr">
            {forecast && (
              <ResponsiveContainer width="100%" height="100%">
                <AreaChart data={forecast.points} margin={{ top: 10, right: 12, left: 0, bottom: 0 }}>
                  <defs>
                    <linearGradient id="nwProjGrad" x1="0" y1="0" x2="0" y2="1">
                      <stop offset="5%" stopColor="#818cf8" stopOpacity={0.45} />
                      <stop offset="95%" stopColor="#818cf8" stopOpacity={0.02} />
                    </linearGradient>
                  </defs>
                  <CartesianGrid strokeDasharray="3 3" stroke="rgba(148,163,184,0.12)" vertical={false} />
                  <XAxis dataKey="month_name" stroke="#64748b" fontSize={12} tickLine={false} axisLine={false} />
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
                    }}
                  formatter={(val: number, name: string) => [
                    fmtMoney(val, 'IRT', settings),
                    name === 'projected_net_worth_irt'
                      ? 'سناریو میانه (P50)'
                      : name === 'p90_net_worth_irt'
                      ? 'سناریو خوش‌بینانه (P90)'
                      : 'سناریو بدبینانه (P10)',
                  ]}
                />
                <Area
                  type="monotone"
                  dataKey="p90_net_worth_irt"
                  stroke="#10b981"
                  strokeDasharray="4 4"
                  strokeWidth={1.5}
                  fill="none"
                />
                <Area
                  type="monotone"
                  dataKey="projected_net_worth_irt"
                  stroke="#818cf8"
                  strokeWidth={3}
                  fill="url(#nwProjGrad)"
                />
                <Area
                  type="monotone"
                  dataKey="p10_net_worth_irt"
                  stroke="#f43f5e"
                  strokeDasharray="4 4"
                  strokeWidth={1.5}
                  fill="none"
                />
              </AreaChart>
            </ResponsiveContainer>
          )}
        </div>
      </div>

      {forecast && (
        <div className="flex flex-wrap items-center justify-between gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/70 px-4 py-2.5 text-[11px]">
          <span className="text-[var(--text-secondary)]">
            {forecast.model_label_fa || 'مدل پیش‌بینی هولت میرا (Holt Damped) + سررسید چک صیادی'}
          </span>
          <div className="tnum flex flex-wrap items-center gap-3">
            {forecast.p10_ending_net_worth_irt != null && (
              <span className="text-rose-400">بدبینانه P10: {fmtMoney(forecast.p10_ending_net_worth_irt, 'IRT', settings)}</span>
            )}
            {forecast.p90_ending_net_worth_irt != null && (
              <span className="text-emerald-400">خوش‌بینانه P90: {fmtMoney(forecast.p90_ending_net_worth_irt, 'IRT', settings)}</span>
            )}
            {forecast.crunch_month_jalali && (
              <span className="rounded-full bg-rose-500/20 px-2.5 py-0.5 font-bold text-rose-400">
                هشدار کمبود نقدینگی محتمل: {fmtDigits(forecast.crunch_month_jalali, settings.persian_digits)}
              </span>
            )}
          </div>
        </div>
      )}
    </div>

    {/* Hidden Periodic Pattern Miner (Offline Inter-Arrival CV Detector) */}
    {patterns.length > 0 && (
      <div className="surface-card p-5 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div>
            <h3 className="text-sm font-bold">الگوهای دوره‌ای کشف‌شده در تراکنش‌ها (الگوریتم آفلاین)</h3>
            <p className="text-[11px] text-[var(--text-muted)]">
              تشخیص خودکار اشتراک‌ها، قبوض و درآمدهای تکرارشونده بر اساس پراکندگی فواصل زمانی (CV) بدون نیاز به هوش مصنوعی
            </p>
          </div>
          <span className="tnum rounded-full bg-indigo-500/15 px-3 py-1 text-[11px] font-bold text-indigo-400">
            {fmtDigits(patterns.length, settings.persian_digits)} الگو
          </span>
        </div>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {patterns.slice(0, 6).map((p) => (
            <div key={p.normalized_title} className="surface-inset p-3.5 space-y-2 text-xs">
              <div className="flex items-center justify-between gap-2">
                <span className="truncate font-bold">{p.display_title}</span>
                <span className="shrink-0 rounded-full bg-indigo-500/15 px-2 py-0.5 text-[10px] font-bold text-indigo-300">
                  {p.frequency_fa}
                </span>
              </div>
              <div className="tnum flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
                <span>میانگین: {fmtMoney(p.avg_amount_irt, 'IRT', settings)}</span>
                <span>{fmtDigits(p.occurrences, settings.persian_digits)} بار تکرار</span>
              </div>
              <div className="flex items-center justify-between pt-1">
                <span className="tnum text-[10px] text-[var(--text-muted)]">
                  موعد بعدی: {fmtDigits(p.predicted_next_jalali, settings.persian_digits)}
                </span>
                {p.already_tracked ? (
                  <span className="text-[10px] font-bold text-emerald-400">✓ در قبوض دوره‌ای ثبت شده</span>
                ) : (
                  <button
                    type="button"
                    onClick={async () => {
                      await api.createRecurring({
                        title: p.display_title,
                        kind: p.kind,
                        amount: p.avg_amount_irt,
                        currency: 'IRT',
                        account_id: accounts[0]?.id,
                        frequency: p.frequency === 'weekly' || p.frequency === 'yearly' ? p.frequency : 'monthly',
                      });
                      pushToast('به قبوض دوره‌ای اضافه شد', p.display_title, 'success');
                      await refreshAll();
                    }}
                    className="rounded-lg bg-indigo-500/15 px-2 py-1 text-[10px] font-bold text-indigo-400 hover:bg-indigo-500/25 cursor-pointer"
                  >
                    + ثبت در دوره‌ای
                  </button>
                )}
              </div>
            </div>
          ))}
        </div>
      </div>
    )}

      {/* Grouped Bar Chart */}
      <div className="surface-card p-5">
        <div className="mb-4 flex items-center justify-between">
          <div>
            <h3 className="text-sm font-bold">مقایسه ماه‌به‌ماه درآمد و هزینه (تقویم شمسی)</h3>
            <p className="text-[11px] text-[var(--text-muted)]">بر اساس معادل تومانی کلیه حساب‌ها</p>
          </div>
          <TrendingUp className="h-4.5 w-4.5 text-indigo-400" />
        </div>
        <div className="h-[260px] w-full" dir="ltr">
          <ResponsiveContainer width="100%" height="100%">
            <BarChart data={overview.monthly_trend} barGap={6}>
              <CartesianGrid strokeDasharray="3 3" stroke="rgba(148,163,184,0.12)" vertical={false} />
              <XAxis dataKey="month_name" stroke="#64748b" fontSize={12} tickLine={false} axisLine={false} />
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
                }}
                formatter={(val: number, name: string) => [
                  fmtMoney(val, 'IRT', settings),
                  name === 'income_irt' ? 'درآمد' : 'هزینه',
                ]}
              />
              <Bar dataKey="income_irt" fill="#10b981" radius={[8, 8, 0, 0]} maxBarSize={36} />
              <Bar dataKey="expense_irt" fill="#f43f5e" radius={[8, 8, 0, 0]} maxBarSize={36} />
            </BarChart>
          </ResponsiveContainer>
        </div>
      </div>

      {/* Category Table + Client Profitability */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="surface-card p-5">
          <h3 className="mb-4 text-sm font-bold">آنالیز دسته‌بندی هزینه‌های {overview.current_month_name} ماه</h3>
          <div className="space-y-3">
            {overview.expense_breakdown.map((item) => (
              <div key={item.category_id} className="space-y-1.5">
                <div className="flex items-center justify-between text-xs">
                  <div className="flex items-center gap-2">
                    <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: item.category_color }} />
                    <span className="font-semibold">{item.category_name}</span>
                    <span className="tnum text-[11px] text-[var(--text-muted)]">
                      ({fmtDigits(item.tx_count, settings.persian_digits)} تراکنش)
                    </span>
                  </div>
                  <div className="tnum font-bold">
                    {fmtMoney(item.total_irt, 'IRT', settings)} ({fmtDigits(item.percent, settings.persian_digits)}٪)
                  </div>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                  <div
                    className="h-full rounded-full"
                    style={{ width: `${item.percent}%`, backgroundColor: item.category_color }}
                  />
                </div>
              </div>
            ))}
          </div>
        </div>

        {IS_FREELANCE_APP ? (
          <div className="surface-card p-5">
            <div className="mb-4 flex items-center justify-between">
              <h3 className="text-sm font-bold">درآمدزایی به تفکیک کارفرمایان فریلنسری</h3>
              <Sparkles className="h-4 w-4 text-amber-400" />
            </div>
            <div className="divide-y divide-[var(--border-subtle)]">
              {clients
                .slice()
                .sort((a, b) => b.total_billed_irt - a.total_billed_irt)
                .map((c) => (
                  <div key={c.id} className="flex items-center justify-between py-3 first:pt-0 last:pb-0 text-xs">
                    <div>
                      <div className="font-bold">{c.name}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">{c.company || 'کارفرمای مستقل'}</div>
                    </div>
                    <div className="text-left">
                      <div className="tnum font-bold text-emerald-400">
                        دریافتی: {fmtMoney(c.total_paid_irt, 'IRT', settings)}
                      </div>
                      {c.outstanding_irt > 0 && (
                        <div className="tnum text-[11px] text-amber-400">
                          مانده: {fmtMoney(c.outstanding_irt, 'IRT', settings)}
                        </div>
                      )}
                    </div>
                  </div>
                ))}
            </div>
          </div>
        ) : (
          <div className="surface-card p-5 space-y-4">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold">
                {IS_PERSONAL_APP ? 'مقایسه ماه قبل با این ماه و وضعیت چک‌ها' : 'وضعیت نقدینگی، چک‌های صیادی و تعهدات'}
              </h3>
              <Sparkles className="h-4 w-4 text-emerald-400" />
            </div>
            {monthComparison.length > 0 ? (
              <div className="divide-y divide-[var(--border-subtle)]">
                {monthComparison.slice(0, 6).map((m) => (
                  <div key={m.category_id} className="flex items-center justify-between py-2.5 first:pt-0 text-xs">
                    <div className="flex items-center gap-2">
                      <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: m.category_color }} />
                      <span className="font-bold">{m.category_name}</span>
                    </div>
                    <div className="text-left">
                      <div className="tnum font-bold">{fmtMoney(m.current_month_irt, 'IRT', settings)}</div>
                      <div className={`tnum text-[11px] ${m.delta_irt > 0 ? 'text-rose-400' : 'text-emerald-400'}`}>
                        {m.delta_irt > 0 ? '+' : ''}
                        {fmtDigits(m.delta_percent, settings.persian_digits)}٪ نسبت به ماه قبل
                      </div>
                    </div>
                  </div>
                ))}
              </div>
            ) : (
              <div className="space-y-2.5 text-xs">
                <div className="flex items-center justify-between rounded-xl bg-[var(--bg-surface-2)] p-3">
                  <span className="text-[var(--text-secondary)]">کل نقدینگی و موجودی بانکی:</span>
                  <span className="tnum font-bold text-emerald-400">{fmtMoney(overview.total_net_worth_irt, 'IRT', settings)}</span>
                </div>
                <div className="flex items-center justify-between rounded-xl bg-[var(--bg-surface-2)] p-3">
                  <span className="text-[var(--text-secondary)]">نرخ پس‌انداز / سود ماهانه:</span>
                  <span className="tnum font-bold text-indigo-400">{fmtDigits(overview.savings_rate_percent, settings.persian_digits)}٪</span>
                </div>
              </div>
            )}
            <div className="rounded-xl bg-[var(--bg-surface-2)] p-3 flex items-center justify-between text-xs">
              <span className="text-[var(--text-secondary)]">چک‌های صیادی پرداختی باز:</span>
              <span className="tnum font-extrabold text-amber-400">
                {fmtMoney(
                  cheques.filter((c) => c.status === 'pending' && c.kind === 'payable').reduce((s, c) => s + c.amount, 0),
                  'IRT',
                  settings
                )}
              </span>
            </div>
          </div>
        )}
      </div>
    </div>
  );
};
