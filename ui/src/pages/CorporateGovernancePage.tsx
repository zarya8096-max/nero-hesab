import React, { useEffect, useState } from 'react';
import {
  Activity,
  Download,
  FileSpreadsheet,
  Landmark,
  Lock,
  Plus,
  Printer,
  Trash2,
  Users,
} from 'lucide-react';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { api, downloadFromApi } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { CashFlowStatement, FiscalClosing, QuarterlyTaxReport, Shareholder } from '../lib/types';

export const CorporateGovernancePage: React.FC = () => {
  const { settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<'tax' | 'cashflow' | 'shareholders' | 'closing'>('tax');
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');

  const [taxRep, setTaxRep] = useState<QuarterlyTaxReport | null>(null);
  const [cashFlow, setCashFlow] = useState<CashFlowStatement | null>(null);
  const [shareholders, setShareholders] = useState<Shareholder[]>([]);
  const [closings, setClosings] = useState<FiscalClosing[]>([]);

  // New Shareholder Modal
  const [shModal, setShModal] = useState(false);
  const [shName, setShName] = useState('');
  const [shNid, setShNid] = useState('');
  const [shPct, setShPct] = useState('');
  const [shCap, setShCap] = useState('');
  const [shRole, setShRole] = useState('سهامدار');

  // Fiscal Year Closing form
  const [fyLabel, setFyLabel] = useState('سال مالی ۱۴۰۵');
  const [fyDate, setFyDate] = useState('');
  const [fyLock, setFyLock] = useState(true);
  const [closingNow, setClosingNow] = useState(false);

  useEffect(() => {
    Promise.all([
      api.getQuarterlyTaxReport(fromDate || undefined, toDate || undefined),
      api.getCashFlowStatement(fromDate || undefined, toDate || undefined),
      api.listShareholders(),
      api.listFiscalClosings(),
    ])
      .then(([t, cf, sh, cl]) => {
        setTaxRep(t);
        setCashFlow(cf);
        setShareholders(sh);
        setClosings(cl);
      })
      .catch(() => {});
  }, [refreshTrigger, fromDate, toDate]);

  const handleAddShareholder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!shName.trim()) return;
    try {
      await api.createShareholder({
        full_name: shName.trim(),
        national_id: shNid.trim() || undefined,
        share_percent: Number(toLatinDigits(shPct)) || 0,
        contributed_capital_irt: Number(toLatinDigits(shCap).replace(/,/g, '')) || 0,
        role_title: shRole.trim() || 'سهامدار',
      });
      setShModal(false);
      setShName('');
      setShNid('');
      setShPct('');
      setShCap('');
      pushToast('سهامدار جدید ثبت شد', shName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت سهامدار ناموفق بود', 'error');
    }
  };

  const handleCloseFiscalYear = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!fyLabel.trim()) return;
    if (!confirm(`آیا مطمئنید حساب‌های موقت «${fyLabel}» بسته و سود/زیان خالص به حساب سود انباشته (3200) منتقل شود؟`)) return;
    setClosingNow(true);
    try {
      const res = await api.closeFiscalYear({
        fiscal_year_label: fyLabel.trim(),
        closing_date: fyDate || undefined,
        lock_period: fyLock,
      });
      pushToast(
        'سال مالی با موفقیت بسته شد',
        `سود خالص منتقل‌شده به ۳۲۰۰: ${fmtMoney(res.net_profit_irt, 'IRT', settings)}`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در بستن سال مالی', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setClosingNow(false);
    }
  };

  const totalPct = shareholders.reduce((s, x) => s + x.share_percent, 0);
  const totalCap = shareholders.reduce((s, x) => s + x.contributed_capital_irt, 0);

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Top Tabs */}
      <div className="no-print surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          {[
            { id: 'tax' as const, label: 'گزارش فصلی (ماده ۱۶۹) و VAT', icon: FileSpreadsheet },
            { id: 'cashflow' as const, label: 'صورت جریان وجوه نقد', icon: Activity },
            { id: 'shareholders' as const, label: 'سهامداران و سرمایه شرکت', icon: Users },
            { id: 'closing' as const, label: 'بستن سال مالی (۳۲۰۰)', icon: Lock },
          ].map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
                  tab === t.id ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {t.label}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          {tab === 'tax' && (
            <button
              onClick={async () => {
                try {
                  const qs = new URLSearchParams();
                  if (fromDate) qs.set('from_date', fromDate);
                  if (toDate) qs.set('to_date', toDate);
                  const q = qs.toString();
                  await downloadFromApi(
                    `/api/v1/corporate/export/vat-csv${q ? `?${q}` : ''}`,
                    'nero-corporate-quarterly-vat.csv'
                  );
                  pushToast('فایل اکسل معاملات فصلی دانلود شد', '', 'success');
                } catch (err) {
                  pushToast('خطا در دانلود', err instanceof Error ? err.message : 'ناموفق', 'error');
                }
              }}
              className="btn-ghost !py-2 !text-xs text-emerald-400"
            >
              <Download className="h-3.5 w-3.5" />
              خروجی اکسل فصلی (CSV)
            </button>
          )}
          <button onClick={() => window.print()} className="btn-ghost !py-2 !text-xs">
            <Printer className="h-3.5 w-3.5" />
            چاپ رسمی
          </button>
        </div>
      </div>

      {/* Date Filter for Tax & Cash Flow */}
      {(tab === 'tax' || tab === 'cashflow') && (
        <div className="no-print surface-card flex flex-wrap items-end gap-3 p-4">
          <div className="w-48">
            <label className="mb-1 block text-[11px] text-[var(--text-muted)]">از تاریخ شمسی (اختیاری)</label>
            <JalaliDatePicker value={fromDate} onChange={setFromDate} persianDigits={settings.persian_digits} placeholder="ابتدای فصل / ماه" />
          </div>
          <div className="w-48">
            <label className="mb-1 block text-[11px] text-[var(--text-muted)]">تا تاریخ شمسی (اختیاری)</label>
            <JalaliDatePicker value={toDate} onChange={setToDate} persianDigits={settings.persian_digits} placeholder="پایان فصل / ماه" />
          </div>
          {(fromDate || toDate) && (
            <button onClick={() => { setFromDate(''); setToDate(''); }} className="btn-ghost !py-2 !text-xs">
              بازگشت به دوره جاری
            </button>
          )}
        </div>
      )}

      {/* TAB 1: QUARTERLY TAX & VAT REPORT */}
      {tab === 'tax' && taxRep && (
        <div className="space-y-5">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">ارزش افزوده فروش (وصولی)</div>
              <div className="tnum mt-1 text-lg font-black text-emerald-400">{fmtMoney(taxRep.total_sales_vat_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">اعتبار ارزش افزوده خرید</div>
              <div className="tnum mt-1 text-lg font-black text-cyan-400">{fmtMoney(taxRep.total_purchases_vat_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">خالص مالیات ارزش افزوده قابل پرداخت</div>
              <div className="tnum mt-1 text-lg font-black text-amber-400">{fmtMoney(taxRep.net_vat_payable_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">مالیات حقوق + کل بیمه دوره</div>
              <div className="tnum mt-1 text-lg font-black text-rose-400">
                {fmtMoney(taxRep.payroll_tax_withheld_irt + taxRep.social_security_total_irt, 'IRT', settings)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
            {[
              { title: `معاملات فروش فصلی (${fmtDigits(taxRep.from_jalali, settings.persian_digits)} تا ${fmtDigits(taxRep.to_jalali, settings.persian_digits)})`, rows: taxRep.sales_by_party },
              { title: 'معاملات خرید و تأمین فصلی (اعتبار مالیاتی)', rows: taxRep.purchases_by_party },
            ].map((sec) => (
              <div key={sec.title} className="surface-card overflow-hidden">
                <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">{sec.title}</div>
                <div className="overflow-x-auto">
                  <table className="w-full text-right text-xs">
                    <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                      <tr>
                        <th className="px-4 py-2.5">طرف حساب</th>
                        <th className="px-4 py-2.5">کد اقتصادی / ملی</th>
                        <th className="px-4 py-2.5">مشمول</th>
                        <th className="px-4 py-2.5">ارزش افزوده</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-[var(--border-subtle)]">
                      {sec.rows.map((r, i) => (
                        <tr key={i}>
                          <td className="px-4 py-2.5 font-bold">{r.party_name}</td>
                          <td className="px-4 py-2.5 font-mono text-[11px] text-[var(--text-muted)]" dir="ltr">
                            {r.economic_code || r.national_id || '—'}
                          </td>
                          <td className="tnum px-4 py-2.5">{fmtMoney(r.taxable_amount_irt, 'IRT', settings)}</td>
                          <td className="tnum px-4 py-2.5 font-bold text-amber-400">{fmtMoney(r.vat_amount_irt, 'IRT', settings)}</td>
                        </tr>
                      ))}
                      {sec.rows.length === 0 && (
                        <tr><td colSpan={4} className="py-8 text-center text-[var(--text-muted)]">موردی در این بازه ثبت نشده است.</td></tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TAB 2: CASH FLOW STATEMENT */}
      {tab === 'cashflow' && cashFlow && (
        <div className="surface-card p-6 space-y-5">
          <div className="flex flex-wrap items-center justify-between border-b border-[var(--border-subtle)] pb-3">
            <div>
              <h3 className="text-base font-black">صورت جریان وجوه نقد استاندارد (Cash Flow Statement)</h3>
              <p className="text-xs text-[var(--text-muted)]">
                بازه: {fmtDigits(cashFlow.from_jalali, settings.persian_digits)} تا {fmtDigits(cashFlow.to_jalali, settings.persian_digits)}
              </p>
            </div>
            <div className="text-left">
              <div className="text-[11px] text-[var(--text-muted)]">مانده نقد و بانک پایان دوره</div>
              <div className="tnum text-lg font-black text-cyan-400">
                {fmtMoney(cashFlow.ending_cash_and_banks_irt, 'IRT', settings)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            {[
              { title: '۱. فعالیت‌های عملیاتی (Operating)', inn: cashFlow.operating_inflow_irt, out: cashFlow.operating_outflow_irt, net: cashFlow.net_operating_irt },
              { title: '۲. فعالیت‌های سرمایه‌گذاری (Investing)', inn: cashFlow.investing_inflow_irt, out: cashFlow.investing_outflow_irt, net: cashFlow.net_investing_irt },
              { title: '۳. فعالیت‌های تأمین مالی (Financing)', inn: cashFlow.financing_inflow_irt, out: cashFlow.financing_outflow_irt, net: cashFlow.net_financing_irt },
            ].map((sec) => (
              <div key={sec.title} className="surface-inset p-4 space-y-2.5 text-xs">
                <div className="font-black text-cyan-400">{sec.title}</div>
                <div className="flex justify-between"><span>ورودی نقد:</span><b className="tnum text-emerald-400">+{fmtMoney(sec.inn, 'IRT', settings)}</b></div>
                <div className="flex justify-between"><span>خروجی نقد:</span><b className="tnum text-rose-400">-{fmtMoney(sec.out, 'IRT', settings)}</b></div>
                <div className="flex justify-between border-t border-[var(--border-subtle)] pt-2 font-black">
                  <span>خالص بخش:</span>
                  <span className={`tnum ${sec.net >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
                    {fmtMoney(sec.net, 'IRT', settings, true)}
                  </span>
                </div>
              </div>
            ))}
          </div>

          <div className="flex items-center justify-between rounded-2xl border border-cyan-500/30 bg-cyan-500/10 p-4 text-sm font-black">
            <span>خالص تغییر در وجه نقد دوره:</span>
            <span className={`tnum text-base ${cashFlow.net_cash_change_irt >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
              {fmtMoney(cashFlow.net_cash_change_irt, 'IRT', settings, true)}
            </span>
          </div>
        </div>
      )}

      {/* TAB 3: SHAREHOLDERS & CAP TABLE */}
      {tab === 'shareholders' && (
        <div className="space-y-4">
          <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-5">
            <div>
              <h3 className="text-sm font-black">دفتر سهام و شرکاء ({fmtDigits(totalPct, settings.persian_digits)}٪ کل سهام)</h3>
              <p className="tnum text-xs text-[var(--text-muted)]">
                مجموع سرمایه ثبت‌شده و آورده سهامداران: <b className="text-emerald-400">{fmtMoney(totalCap, 'IRT', settings)}</b>
              </p>
            </div>
            <button onClick={() => setShModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              افزودن سهامدار جدید
            </button>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
            {shareholders.map((s) => (
              <div key={s.id} className="surface-card p-5 space-y-3">
                <div className="flex items-start justify-between">
                  <div>
                    <div className="text-sm font-black">{s.full_name}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">{s.role_title}</div>
                  </div>
                  <button
                    onClick={async () => {
                      if (!confirm(`سهامدار «${s.full_name}» حذف شود؟`)) return;
                      await api.deleteShareholder(s.id);
                      pushToast('سهامدار حذف شد', s.full_name, 'info');
                      await refreshAll();
                    }}
                    className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
                <div className="flex items-center justify-between text-xs">
                  <span className="rounded-full bg-indigo-500/15 px-2.5 py-0.5 font-bold text-indigo-400 tnum">
                    {fmtDigits(s.share_percent, settings.persian_digits)}٪ سهام
                  </span>
                  <span className="tnum font-black text-emerald-400">{fmtMoney(s.contributed_capital_irt, 'IRT', settings)}</span>
                </div>
                {s.national_id && (
                  <div className="font-mono text-[11px] text-[var(--text-muted)]" dir="ltr">ID: {s.national_id}</div>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TAB 4: FISCAL YEAR CLOSING */}
      {tab === 'closing' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <form onSubmit={handleCloseFiscalYear} className="surface-card p-5 space-y-4 lg:col-span-5">
            <div className="flex items-center gap-2 text-sm font-black text-amber-400">
              <Landmark className="h-5 w-5" />
              عملیات رسمی بستن سال مالی و حساب‌های موقت
            </div>
            <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
              با اجرای بستن دوره، تمامی حساب‌های درآمد (۴۱۰۰)، بهای تمام‌شده (۵۱۰۰) و هزینه‌ها (۶۱۰۰) با یک سند اختتامیه تراز به حساب <b>سود و زیان انباشته (۳۲۰۰)</b> بسته شده و تاریخ دوره در برابر هرگونه تغییر قفل می‌شود.
            </p>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">عنوان سال / دوره مالی *</label>
              <input required value={fyLabel} onChange={(e) => setFyLabel(e.target.value)} className="input-field" />
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">تاریخ اختتامیه (اختیاری — پیش‌فرض امروز)</label>
              <JalaliDatePicker value={fyDate} onChange={setFyDate} persianDigits={settings.persian_digits} placeholder="امروز" />
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input type="checkbox" checked={fyLock} onChange={(e) => setFyLock(e.target.checked)} className="accent-amber-500" />
              فعال‌سازی خودکار قفل دوره مالی پس از ثبت سند اختتامیه
            </label>
            <button type="submit" disabled={closingNow} className="btn-primary w-full">
              <Lock className="h-4 w-4" />
              {closingNow ? 'در حال صدور سند اختتامیه...' : 'بستن سال مالی و انتقال به سود انباشته (۳۲۰۰)'}
            </button>
          </form>

          <div className="surface-card p-5 space-y-3 lg:col-span-7">
            <h3 className="text-sm font-bold">تاریخچه دوره‌های مالی بسته‌شده</h3>
            {closings.length === 0 ? (
              <div className="py-10 text-center text-xs text-[var(--text-muted)]">
                هنوز سال مالی بسته‌نشده است.
              </div>
            ) : (
              <div className="space-y-3">
                {closings.map((c) => (
                  <div key={c.id} className="surface-inset p-4 space-y-2 text-xs">
                    <div className="flex items-center justify-between">
                      <span className="font-black text-sm">{c.fiscal_year_label}</span>
                      <span className="tnum text-[11px] text-[var(--text-muted)]">
                        تاریخ اختتامیه: {fmtDigits(c.jalali_closing_date, settings.persian_digits)}
                      </span>
                    </div>
                    <div className="grid grid-cols-3 gap-2 pt-1 tnum">
                      <div>درآمد: <b className="text-emerald-400">{fmtMoney(c.total_revenue_irt, 'IRT', settings)}</b></div>
                      <div>هزینه‌ها: <b className="text-rose-400">{fmtMoney(c.total_expenses_irt + c.total_cogs_irt, 'IRT', settings)}</b></div>
                      <div>سود خالص (۳۲۰۰): <b className="text-cyan-400">{fmtMoney(c.net_profit_irt, 'IRT', settings, true)}</b></div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* New Shareholder Modal */}
      {shModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setShModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ثبت سهامدار جدید در دفتر سهام</h3>
            <form onSubmit={handleAddShareholder} className="space-y-3">
              <input required value={shName} onChange={(e) => setShName(e.target.value)} placeholder="نام شخص حقیقی یا حقوقی *" className="input-field" />
              <input value={shRole} onChange={(e) => setShRole(e.target.value)} placeholder="سمت در هیئت‌مدیره" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input required value={shPct} onChange={(e) => setShPct(e.target.value)} placeholder="درصد سهام (مثلاً 25) *" className="input-field tnum" dir="ltr" />
                <input required value={shCap} onChange={(e) => setShCap(e.target.value)} placeholder="سرمایه آورده (تومان) *" className="input-field tnum" dir="ltr" />
              </div>
              <input value={shNid} onChange={(e) => setShNid(e.target.value)} placeholder="کد ملی / شناسه ملی" className="input-field font-mono text-xs" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setShModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره سهامدار</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
