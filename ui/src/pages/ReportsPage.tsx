import React from 'react';
import { Download, FileJson, Printer, ShieldCheck, TrendingUp } from 'lucide-react';
import { Bar, BarChart, CartesianGrid, ResponsiveContainer, Tooltip, XAxis, YAxis } from 'recharts';
import { api, getApiBase } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtCompactToman, fmtDigits, fmtMoney } from '../lib/format';

export const ReportsPage: React.FC = () => {
  const { overview, clients, settings, pushToast } = useApp();

  if (!overview) return null;

  const downloadJson = async () => {
    const data = await api.exportJson();
    const blob = new Blob([JSON.stringify(data, null, 2)], { type: 'application/json' });
    const url = URL.createObjectURL(blob);
    const a = document.createElement('a');
    a.href = url;
    a.download = `nero-hesab-backup-${overview.current_jalali_date.replace(/\//g, '-')}.json`;
    a.click();
    URL.revokeObjectURL(url);
    pushToast('فایل پشتیبان JSON دانلود شد', 'شامل تمام حساب‌ها، تراکنش‌ها و پروژه‌ها', 'success');
  };

  const total6mIncome = overview.monthly_trend.reduce((s, m) => s + m.income_irt, 0);
  const total6mExpense = overview.monthly_trend.reduce((s, m) => s + m.expense_irt, 0);
  const total6mNet = total6mIncome - total6mExpense;

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Export Toolbar */}
      <div className="no-print surface-card flex flex-wrap items-center justify-between gap-4 p-4">
        <div>
          <h2 className="text-sm font-bold">گزارش جامع عملکرد مالی و فریلنسری</h2>
          <p className="text-xs text-[var(--text-muted)]">
            تاریخ گزارش: {fmtDigits(overview.current_jalali_date, settings.persian_digits)} ({overview.current_month_name})
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          <a href={`${getApiBase()}/api/v1/export/csv`} download="nero-hesab-transactions.csv" className="btn-ghost !text-xs">
            <Download className="h-4 w-4 text-emerald-400" />
            خروجی اکسل (CSV)
          </a>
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

      {/* Grouped Bar Chart */}
      <div className="surface-card p-5">
        <div className="mb-4 flex items-center justify-between">
          <div>
            <h3 className="text-sm font-bold">مقایسه ماه‌به‌ماه درآمد و هزینه (تقویم شمسی)</h3>
            <p className="text-[11px] text-[var(--text-muted)]">بر اساس معادل تومانی کلیه حساب‌ها</p>
          </div>
          <TrendingUp className="h-4.5 w-4.5 text-indigo-400" />
        </div>
        <div className="h-[280px] w-full" dir="ltr">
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

        <div className="surface-card p-5">
          <h3 className="mb-4 text-sm font-bold">درآمدزایی به تفکیک کارفرمایان فریلنسری</h3>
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
      </div>
    </div>
  );
};
