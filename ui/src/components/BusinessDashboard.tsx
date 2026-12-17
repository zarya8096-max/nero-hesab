import React from 'react';
import {
  AlertTriangle,
  ArrowLeft,
  BadgeDollarSign,
  Box,
  FileText,
  Package,
  Scale,
  ShieldCheck,
  ShoppingCart,
  Store,
  TrendingUp,
  Users,
} from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney } from '../lib/format';
import { BankCard } from './BankCard';

export const BusinessDashboard: React.FC = () => {
  const { businessSummary, overview, accounts, ledgerIntegrity, settings, setPage, openQuickAdd } = useApp();

  if (!businessSummary || !overview) {
    return (
      <div className="flex h-64 items-center justify-center text-sm text-[var(--text-muted)]">
        در حال آماده‌سازی داشبورد فروشگاه و انبار...
      </div>
    );
  }

  const bs = businessSummary;

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Low Stock Urgent Alert Banner */}
      {bs.low_stock_count > 0 && (
        <div
          onClick={() => setPage('inventory')}
          className="flex cursor-pointer flex-wrap items-center justify-between gap-3 rounded-2xl border border-rose-500/35 bg-rose-500/10 px-4 py-3 text-xs transition hover:bg-rose-500/15"
        >
          <div className="flex items-center gap-2.5">
            <AlertTriangle className="h-4.5 w-4.5 shrink-0 text-rose-400" />
            <span>
              <b>هشدار اتمام موجودی انبار:</b>{' '}
              <b className="tnum">{fmtDigits(bs.low_stock_count, settings.persian_digits)} کالا</b> به نقطه سفارش رسیده‌اند (
              {bs.low_stock_products.slice(0, 2).map((p) => `${p.name}: ${fmtDigits(p.stock_qty, settings.persian_digits)} ${p.unit}`).join(' • ')}).
            </span>
          </div>
          <span className="font-bold text-rose-300">بررسی انبار و ثبت خرید ←</span>
        </div>
      )}

      {/* HERO ROW: Today's Shop Sales & Profit + Quick POS Actions */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div
          style={{
            background:
              settings.theme === 'light'
                ? 'linear-gradient(135deg, #78350f 0%, #b45309 55%, #1e293b 100%)'
                : 'linear-gradient(135deg, #271a07 0%, #1c1726 55%, #0f172a 100%)',
          }}
          className="relative flex flex-col justify-between overflow-hidden rounded-2xl border border-amber-500/30 p-6 text-white shadow-2xl xl:col-span-7"
        >
          <div className="pointer-events-none absolute -top-20 -left-16 h-56 w-56 rounded-full bg-amber-400/20 blur-3xl" />

          <div className="relative z-10 flex flex-wrap items-start justify-between gap-3">
            <div>
              <div className="flex items-center gap-2">
                <Store className="h-4 w-4 text-amber-300" />
                <span className="text-xs font-medium text-amber-100/90">
                  {settings.business_name || 'فروشگاه شما'} • فروش امروز ({fmtDigits(bs.jalali_today, settings.persian_digits)})
                </span>
              </div>
              <div className="tnum mt-2.5 text-3xl font-black tracking-tight sm:text-4xl">
                {fmtMoney(bs.today_sales_irt, 'IRT', settings)}
              </div>
              <div className="mt-2 flex flex-wrap items-center gap-3 text-xs text-white/80">
                <span className="tnum rounded-lg bg-emerald-400/20 px-2.5 py-1 font-bold text-emerald-200">
                  سود ناخالص امروز: {fmtMoney(bs.today_profit_irt, 'IRT', settings)}
                </span>
                <span className="tnum rounded-lg bg-white/10 px-2.5 py-1">
                  {fmtDigits(bs.today_invoice_count, settings.persian_digits)} فاکتور فروش امروز
                </span>
              </div>
            </div>

            {ledgerIntegrity && (
              <button
                onClick={() => setPage('accounting')}
                className="flex items-center gap-1.5 rounded-xl border border-emerald-400/30 bg-emerald-400/15 px-3 py-1.5 text-[11px] font-bold text-emerald-200 hover:bg-emerald-400/25 cursor-pointer"
              >
                <ShieldCheck className="h-3.5 w-3.5" />
                تراز دوطرفه دقیق ({fmtDigits(ledgerIntegrity.score, settings.persian_digits)}/۱۰۰)
              </button>
            )}
          </div>

          <div className="relative z-10 mt-6 flex flex-wrap gap-2">
            <button
              onClick={() => setPage('pos')}
              className="flex flex-1 min-w-[140px] items-center justify-center gap-2 rounded-xl bg-amber-500 px-4 py-3 text-xs font-black text-slate-950 shadow-lg shadow-amber-500/30 hover:bg-amber-400 transition cursor-pointer"
            >
              <ShoppingCart className="h-4 w-4" />
              صندوق فروش سریع (POS)
            </button>
            <button
              onClick={() => setPage('inventory')}
              className="flex flex-1 min-w-[120px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <Package className="h-4 w-4 text-amber-300" />
              انبار و فاکتور خرید
            </button>
            <button
              onClick={() => setPage('parties')}
              className="flex flex-1 min-w-[120px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <Users className="h-4 w-4 text-emerald-300" />
              فاکتورها و اشخاص
            </button>
            <button
              onClick={() => openQuickAdd('expense')}
              className="flex flex-1 min-w-[110px] items-center justify-center gap-1.5 rounded-xl bg-white/15 px-3 py-2.5 text-xs font-bold text-white hover:bg-white/25 transition cursor-pointer"
            >
              <BadgeDollarSign className="h-4 w-4 text-rose-300" />
              هزینه جاری مغازه
            </button>
          </div>
        </div>

        {/* Monthly Executive P&L Snapshot */}
        <div className="surface-card p-5 xl:col-span-5 flex flex-col justify-between space-y-4">
          <div className="flex items-center justify-between">
            <div>
              <span className="text-xs text-[var(--text-muted)]">خلاصه سود و زیان {bs.month_name} ماه</span>
              <div className="tnum mt-1 text-2xl font-black text-emerald-400">
                {fmtMoney(bs.monthly_net_profit_irt, 'IRT', settings, true)}
              </div>
              <div className="text-[11px] text-[var(--text-secondary)]">سود خالص پس از بهای کالا و هزینه‌های جاری</div>
            </div>
            <button
              onClick={() => setPage('accounting')}
              className="btn-ghost !py-1.5 !text-xs text-indigo-400"
            >
              <Scale className="h-3.5 w-3.5" />
              صورت سود و زیان
            </button>
          </div>

          <div className="grid grid-cols-2 gap-2.5 text-xs">
            <div className="surface-inset p-3">
              <div className="text-[10px] text-[var(--text-muted)]">فروش خالص ماه</div>
              <div className="tnum mt-1 font-black">{fmtMoney(bs.monthly_sales_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-inset p-3">
              <div className="text-[10px] text-[var(--text-muted)]">
                سود ناخالص ({fmtDigits(bs.monthly_gross_margin_percent, settings.persian_digits)}٪)
              </div>
              <div className="tnum mt-1 font-black text-indigo-400">
                {fmtMoney(bs.monthly_gross_profit_irt, 'IRT', settings)}
              </div>
            </div>
            <div className="surface-inset p-3">
              <div className="text-[10px] text-[var(--text-muted)]">بهای تمام‌شده (COGS)</div>
              <div className="tnum mt-1 font-bold text-amber-400">{fmtMoney(bs.monthly_cogs_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-inset p-3">
              <div className="text-[10px] text-[var(--text-muted)]">هزینه‌های جاری فروشگاه</div>
              <div className="tnum mt-1 font-bold text-rose-400">
                {fmtMoney(bs.monthly_operating_expenses_irt, 'IRT', settings)}
              </div>
            </div>
          </div>
        </div>
      </div>

      {/* KPI STRIP: Inventory Valuation, Customer Receivables, Supplier Payables, VAT */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <div onClick={() => setPage('inventory')} className="surface-card surface-card-hover cursor-pointer p-4 space-y-1">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>ارزش انبار (بهای میانگین)</span>
            <Box className="h-4 w-4 text-amber-400" />
          </div>
          <div className="tnum text-lg font-black">{fmtMoney(bs.total_inventory_cost_irt, 'IRT', settings)}</div>
          <div className="tnum text-[11px] text-[var(--text-muted)]">
            ارزش فروش: {fmtMoney(bs.total_inventory_retail_irt, 'IRT', settings)} • {fmtDigits(bs.total_products_count, settings.persian_digits)} کالا
          </div>
        </div>

        <div onClick={() => setPage('parties')} className="surface-card surface-card-hover cursor-pointer p-4 space-y-1">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>طلب از مشتریان (نسیه)</span>
            <TrendingUp className="h-4 w-4 text-emerald-400" />
          </div>
          <div className="tnum text-lg font-black text-emerald-400">
            {fmtMoney(bs.total_customer_receivables_irt, 'IRT', settings)}
          </div>
          <div className="tnum text-[11px] text-[var(--text-muted)]">
            + چک دریافتی باز: {fmtMoney(bs.pending_cheques_receivable_irt, 'IRT', settings)}
          </div>
        </div>

        <div onClick={() => setPage('parties')} className="surface-card surface-card-hover cursor-pointer p-4 space-y-1">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>بدهی به تأمین‌کنندگان</span>
            <Users className="h-4 w-4 text-rose-400" />
          </div>
          <div className="tnum text-lg font-black text-rose-400">
            {fmtMoney(bs.total_supplier_payables_irt, 'IRT', settings)}
          </div>
          <div className="tnum text-[11px] text-[var(--text-muted)]">
            + چک پرداختی باز: {fmtMoney(bs.pending_cheques_payable_irt, 'IRT', settings)}
          </div>
        </div>

        <div onClick={() => setPage('accounting')} className="surface-card surface-card-hover cursor-pointer p-4 space-y-1">
          <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
            <span>مالیات ارزش افزوده وصولی ماه</span>
            <FileText className="h-4 w-4 text-indigo-400" />
          </div>
          <div className="tnum text-lg font-black text-indigo-400">
            {fmtMoney(bs.monthly_vat_collected_irt, 'IRT', settings)}
          </div>
          <div className="text-[11px] text-[var(--text-muted)]">آماده گزارش فصلی مالیات</div>
        </div>
      </div>

      {/* Bank / POS / Cash Accounts */}
      <div>
        <div className="mb-3 flex items-center justify-between">
          <h3 className="text-sm font-bold">کارتخوان، صندوق و حساب‌های تجاری</h3>
          <button onClick={() => setPage('accounts')} className="flex items-center gap-1 text-xs font-semibold text-amber-400 cursor-pointer">
            مدیریت حساب‌ها <ArrowLeft className="h-3.5 w-3.5" />
          </button>
        </div>
        <div className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
          {accounts.slice(0, 4).map((acc) => (
            <BankCard key={acc.id} account={acc} settings={settings} onClick={() => setPage('accounts')} />
          ))}
        </div>
      </div>

      {/* Top Selling Products + Recent Commercial Invoices */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-12">
        <div className="surface-card p-5 xl:col-span-5 space-y-3">
          <h3 className="text-sm font-bold">پرفروش‌ترین و پرسودترین کالاهای ماه</h3>
          <div className="space-y-2">
            {bs.top_products.map((tp, idx) => (
              <div key={tp.product_id} className="surface-inset flex items-center justify-between gap-2 p-3 text-xs">
                <div className="min-w-0 flex items-center gap-2.5">
                  <span className="tnum flex h-6 w-6 shrink-0 items-center justify-center rounded-lg bg-amber-500/15 font-black text-amber-400">
                    {fmtDigits(idx + 1, settings.persian_digits)}
                  </span>
                  <div className="min-w-0">
                    <div className="truncate font-bold">{tp.name}</div>
                    <div className="tnum text-[10px] text-[var(--text-muted)]">
                      فروش: {fmtDigits(tp.qty_sold, settings.persian_digits)} عدد
                    </div>
                  </div>
                </div>
                <div className="text-left shrink-0">
                  <div className="tnum font-bold">{fmtMoney(tp.revenue_irt, 'IRT', settings)}</div>
                  <div className="tnum text-[10px] font-bold text-emerald-400">
                    سود: +{fmtMoney(tp.profit_irt, 'IRT', settings)}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>

        <div className="surface-card p-5 xl:col-span-7 space-y-3">
          <div className="flex items-center justify-between">
            <h3 className="text-sm font-bold">آخرین فاکتورهای فروش و خرید</h3>
            <button onClick={() => setPage('parties')} className="text-xs font-semibold text-amber-400 cursor-pointer">
              مشاهده همه ←
            </button>
          </div>
          <div className="space-y-2">
            {bs.recent_invoices.map((inv) => (
              <div key={inv.id} className="surface-inset flex items-center justify-between gap-3 p-3 text-xs">
                <div className="min-w-0">
                  <div className="flex items-center gap-2">
                    <span className="font-mono font-bold text-amber-400" dir="ltr">{inv.invoice_number}</span>
                    <span
                      className={`rounded-md px-1.5 py-0.5 text-[10px] font-bold ${
                        inv.kind === 'sale'
                          ? 'bg-emerald-500/15 text-emerald-400'
                          : inv.kind === 'purchase'
                          ? 'bg-indigo-500/15 text-indigo-400'
                          : 'bg-rose-500/15 text-rose-400'
                      }`}
                    >
                      {inv.kind === 'sale' ? 'فروش' : inv.kind === 'purchase' ? 'خرید' : 'مرجوعی'}
                    </span>
                    <span className="truncate font-semibold">{inv.party_name}</span>
                  </div>
                  <div className="tnum mt-0.5 text-[10px] text-[var(--text-muted)]">
                    {fmtDigits(inv.jalali_issue_date, settings.persian_digits)} • {fmtDigits(inv.items.length, settings.persian_digits)} قلم کالا
                  </div>
                </div>
                <div className="text-left shrink-0">
                  <div className="tnum font-black">{fmtMoney(inv.total, 'IRT', settings)}</div>
                  <div
                    className={`text-[10px] font-bold ${
                      inv.status === 'paid' ? 'text-emerald-400' : 'text-amber-400'
                    }`}
                  >
                    {inv.status === 'paid' ? 'تسویه‌شده' : `مانده: ${fmtMoney(inv.remaining_amount, 'IRT', settings)}`}
                  </div>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};
