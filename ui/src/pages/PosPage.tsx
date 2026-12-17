import React, { useMemo, useRef, useState } from 'react';
import {
  Barcode,
  CheckCircle2,
  CreditCard,
  Minus,
  Plus,
  Printer,
  Search,
  ShoppingCart,
  Trash2,
  X,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { BusinessInvoice, Product } from '../lib/types';

interface CartRow {
  product: Product;
  qty: number;
  unitPrice: number;
  discount: number;
}

export const PosPage: React.FC = () => {
  const { products, parties, accounts, settings, refreshAll, pushToast } = useApp();
  const [search, setSearch] = useState('');
  const [catFilter, setCatFilter] = useState('همه');
  const [cart, setCart] = useState<CartRow[]>([]);
  const [partyId, setPartyId] = useState('');
  const [paymentMethod, setPaymentMethod] = useState<'pos_card' | 'cash' | 'transfer' | 'credit'>('pos_card');
  const [accountId, setAccountId] = useState(accounts[0]?.id ?? '');
  const [invoiceDiscount, setInvoiceDiscount] = useState('0');
  const [applyVat, setApplyVat] = useState(true);
  const [paidOverride, setPaidOverride] = useState('');
  const [notes, setNotes] = useState('');
  const [submitting, setSubmitting] = useState(false);
  const [receiptInvoice, setReceiptInvoice] = useState<BusinessInvoice | null>(null);
  const [receiptMode, setReceiptMode] = useState<'thermal' | 'a4'>('thermal');
  const searchRef = useRef<HTMLInputElement>(null);

  const categories = useMemo(() => {
    const s = new Set<string>(['همه']);
    products.forEach((p) => s.add(p.category));
    return Array.from(s);
  }, [products]);

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return products.filter((p) => {
      if (catFilter !== 'همه' && p.category !== catFilter) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.sku.toLowerCase().includes(q) ||
        (p.barcode ?? '').toLowerCase().includes(q)
      );
    });
  }, [products, search, catFilter]);

  const addToCart = (p: Product) => {
    if (!p.is_service && p.stock_qty <= 0) {
      pushToast('اتمام موجودی', `موجودی «${p.name}» در انبار صفر است`, 'error');
      return;
    }
    setCart((prev) => {
      const idx = prev.findIndex((r) => r.product.id === p.id);
      if (idx >= 0) {
        const cur = prev[idx];
        if (!p.is_service && cur.qty + 1 > p.stock_qty) {
          pushToast('سقف موجودی انبار', `حداکثر موجودی ${p.stock_qty} ${p.unit} است`, 'info');
          return prev;
        }
        return prev.map((r, i) => (i === idx ? { ...r, qty: r.qty + 1 } : r));
      }
      return [...prev, { product: p, qty: 1, unitPrice: p.sell_price, discount: 0 }];
    });
  };

  // Enter key on barcode/SKU scanner immediately adds matched product to cart!
  const handleBarcodeEnter = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key !== 'Enter') return;
    e.preventDefault();
    const q = search.trim().toLowerCase();
    if (!q) return;
    const exact = products.find(
      (p) => (p.barcode ?? '').toLowerCase() === q || p.sku.toLowerCase() === q
    );
    const target = exact ?? (filtered.length === 1 ? filtered[0] : null);
    if (target) {
      addToCart(target);
      setSearch('');
      searchRef.current?.focus();
    }
  };

  const subtotal = cart.reduce((s, r) => s + Math.max(0, r.qty * r.unitPrice - r.discount), 0);
  const invDisc = Math.min(subtotal, Math.max(0, Number(toLatinDigits(invoiceDiscount).replace(/,/g, '')) || 0));
  const vatRate = applyVat ? settings.default_vat_percent ?? 10 : 0;
  const taxableBase = cart
    .filter((r) => !r.product.vat_exempt)
    .reduce((s, r) => s + Math.max(0, r.qty * r.unitPrice - r.discount), 0);
  const discRatio = subtotal > 0 ? (subtotal - invDisc) / subtotal : 1;
  const vatAmt = Math.round(taxableBase * discRatio * (vatRate / 100));
  const grandTotal = Math.round(subtotal - invDisc + vatAmt);
  const estCogs = cart.reduce(
    (s, r) => s + (r.product.is_service ? 0 : r.qty * (r.product.avg_cost || r.product.buy_price)),
    0
  );
  const estProfit = Math.round(subtotal - invDisc - estCogs);

  const handleCheckout = async () => {
    if (cart.length === 0 || submitting) return;
    if (paymentMethod === 'credit' && !partyId) {
      pushToast('انتخاب مشتری الزامی است', 'برای فروش نسیه لطفاً مشتری را از لیست انتخاب کنید', 'error');
      return;
    }
    setSubmitting(true);
    try {
      const paidVal =
        paymentMethod === 'credit'
          ? Number(toLatinDigits(paidOverride).replace(/,/g, '')) || 0
          : paidOverride.trim() !== ''
          ? Number(toLatinDigits(paidOverride).replace(/,/g, '')) || 0
          : grandTotal;

      const inv = await api.createBusinessInvoice({
        kind: 'sale',
        party_id: partyId || undefined,
        items: cart.map((r) => ({
          product_id: r.product.id,
          name: r.product.name,
          unit: r.product.unit,
          quantity: r.qty,
          unit_price: r.unitPrice,
          discount: r.discount,
          vat_exempt: r.product.vat_exempt,
        })),
        discount: invDisc,
        vat_percent: vatRate,
        paid_amount: paidVal,
        payment_method: paymentMethod,
        account_id: accountId || accounts[0]?.id,
        notes: notes.trim() || undefined,
      });
      setCart([]);
      setInvoiceDiscount('0');
      setPaidOverride('');
      setNotes('');
      setReceiptInvoice(inv);
      pushToast(
        'فروش ثبت شد!',
        `فاکتور ${inv.invoice_number} — انبار کسر و سند دوطرفه صادر شد`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت فروش', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setSubmitting(false);
    }
  };

  const customers = parties.filter((p) => p.kind === 'customer' || p.kind === 'both');

  return (
    <div className="animate-in grid grid-cols-1 gap-5 pb-8 xl:grid-cols-12">
      {/* Left: Barcode Search & Fast Product Grid */}
      <div className="space-y-4 xl:col-span-7">
        <div className="surface-card p-4 space-y-3">
          <div className="relative">
            <Barcode className="pointer-events-none absolute right-3.5 top-1/2 h-4.5 w-4.5 -translate-y-1/2 text-amber-400" />
            <input
              ref={searchRef}
              autoFocus
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              onKeyDown={handleBarcodeEnter}
              placeholder="اسکن بارکد (Enter = افزودن فوری)، جستجوی نام کالا یا کد SKU..."
              className="input-field !pr-11 !py-3 text-sm"
            />
            <Search className="pointer-events-none absolute left-3.5 top-1/2 h-4 w-4 -translate-y-1/2 text-[var(--text-muted)]" />
          </div>

          <div className="flex flex-wrap gap-1.5">
            {categories.map((cat) => (
              <button
                key={cat}
                onClick={() => setCatFilter(cat)}
                className={`rounded-xl px-3 py-1.5 text-xs font-bold transition cursor-pointer ${
                  catFilter === cat
                    ? 'bg-amber-500 text-slate-950'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {cat}
              </button>
            ))}
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
          {filtered.map((p) => {
            const outOfStock = !p.is_service && p.stock_qty <= 0;
            return (
              <button
                key={p.id}
                disabled={outOfStock}
                onClick={() => addToCart(p)}
                className={`surface-card surface-card-hover flex flex-col justify-between p-4 text-right transition cursor-pointer disabled:opacity-45 disabled:cursor-not-allowed ${
                  p.is_low_stock ? 'border-rose-500/35' : ''
                }`}
              >
                <div>
                  <div className="flex items-center justify-between gap-2">
                    <span className="font-mono text-[10px] text-[var(--text-muted)]">{p.sku}</span>
                    {p.is_service ? (
                      <span className="rounded-md bg-indigo-500/15 px-1.5 py-0.5 text-[10px] font-bold text-indigo-400">
                        خدمت
                      </span>
                    ) : (
                      <span
                        className={`tnum rounded-md px-1.5 py-0.5 text-[10px] font-bold ${
                          outOfStock
                            ? 'bg-rose-500/20 text-rose-400'
                            : p.is_low_stock
                            ? 'bg-amber-500/20 text-amber-400'
                            : 'bg-emerald-500/15 text-emerald-400'
                        }`}
                      >
                        موجودی: {fmtDigits(p.stock_qty, settings.persian_digits)} {p.unit}
                      </span>
                    )}
                  </div>
                  <div className="mt-2 line-clamp-2 text-xs font-bold leading-5">{p.name}</div>
                </div>
                <div className="mt-3 flex items-center justify-between border-t border-[var(--border-subtle)] pt-2.5">
                  <span className="tnum text-sm font-black text-amber-400">
                    {fmtMoney(p.sell_price, 'IRT', settings)}
                  </span>
                  <span className="flex h-6 w-6 items-center justify-center rounded-lg bg-amber-500/15 text-amber-400">
                    <Plus className="h-3.5 w-3.5" />
                  </span>
                </div>
              </button>
            );
          })}
        </div>
      </div>

      {/* Right: Live POS Register Cart & Checkout */}
      <div className="surface-card flex flex-col justify-between p-5 xl:col-span-5 space-y-4">
        <div className="space-y-4">
          <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
            <div className="flex items-center gap-2">
              <ShoppingCart className="h-5 w-5 text-amber-400" />
              <h2 className="text-sm font-black">سبد فروش و صندوق POS</h2>
            </div>
            {cart.length > 0 && (
              <button
                onClick={() => setCart([])}
                className="text-[11px] font-semibold text-rose-400 hover:underline cursor-pointer"
              >
                پاک کردن سبد
              </button>
            )}
          </div>

          {/* Customer Selector */}
          <div>
            <label className="mb-1 block text-[11px] text-[var(--text-muted)]">مشتری / خریدار</label>
            <select value={partyId} onChange={(e) => setPartyId(e.target.value)} className="input-field !py-2 !text-xs">
              <option value="">مشتری رهگذر (فروش نقدی / کارتخوان)</option>
              {customers.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name} {c.balance_irt > 0 ? `(بدهی فعلی: ${fmtMoney(c.balance_irt, 'IRT', settings)})` : ''}
                </option>
              ))}
            </select>
          </div>

          {/* Cart Items */}
          <div className="max-h-[260px] space-y-2 overflow-y-auto">
            {cart.length === 0 ? (
              <div className="surface-inset py-10 text-center text-xs text-[var(--text-muted)]">
                کالایی انتخاب نشده است — روی کالاها کلیک کنید یا بارکد اسکن کنید
              </div>
            ) : (
              cart.map((row) => (
                <div key={row.product.id} className="surface-inset flex items-center justify-between gap-2 p-3 text-xs">
                  <div className="min-w-0 flex-1">
                    <div className="truncate font-bold">{row.product.name}</div>
                    <div className="tnum text-[10px] text-[var(--text-muted)]">
                      فی: {fmtMoney(row.unitPrice, 'IRT', settings)} × {fmtDigits(row.qty, settings.persian_digits)}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <button
                      onClick={() =>
                        setCart((prev) =>
                          prev
                            .map((r) => (r.product.id === row.product.id ? { ...r, qty: r.qty - 1 } : r))
                            .filter((r) => r.qty > 0)
                        )
                      }
                      className="flex h-6 w-6 items-center justify-center rounded-lg bg-[var(--bg-surface)] hover:bg-rose-500/20 hover:text-rose-400 cursor-pointer"
                    >
                      <Minus className="h-3 w-3" />
                    </button>
                    <span className="tnum w-6 text-center font-black">{fmtDigits(row.qty, settings.persian_digits)}</span>
                    <button
                      onClick={() => addToCart(row.product)}
                      className="flex h-6 w-6 items-center justify-center rounded-lg bg-[var(--bg-surface)] hover:bg-emerald-500/20 hover:text-emerald-400 cursor-pointer"
                    >
                      <Plus className="h-3 w-3" />
                    </button>
                    <button
                      onClick={() => setCart((prev) => prev.filter((r) => r.product.id !== row.product.id))}
                      className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              ))
            )}
          </div>

          {/* Discount, VAT & Payment Method */}
          <div className="space-y-3 border-t border-[var(--border-subtle)] pt-3 text-xs">
            <div className="grid grid-cols-2 gap-2">
              <div>
                <label className="mb-1 block text-[10px] text-[var(--text-muted)]">تخفیف فاکتور (تومان)</label>
                <input
                  value={invoiceDiscount}
                  onChange={(e) => setInvoiceDiscount(e.target.value)}
                  className="input-field tnum !py-1.5 !text-xs"
                  dir="ltr"
                />
              </div>
              <div className="flex items-end pb-1">
                <label className="flex cursor-pointer items-center gap-2 font-semibold">
                  <input
                    type="checkbox"
                    checked={applyVat}
                    onChange={(e) => setApplyVat(e.target.checked)}
                    className="accent-amber-500"
                  />
                  مالیات ارزش افزوده ({fmtDigits(settings.default_vat_percent ?? 10, settings.persian_digits)}٪)
                </label>
              </div>
            </div>

            <div className="grid grid-cols-4 gap-1.5">
              {[
                { id: 'pos_card' as const, label: 'کارتخوان' },
                { id: 'cash' as const, label: 'نقدی' },
                { id: 'transfer' as const, label: 'کارت‌به‌کارت' },
                { id: 'credit' as const, label: 'نسیه' },
              ].map((pm) => (
                <button
                  key={pm.id}
                  type="button"
                  onClick={() => setPaymentMethod(pm.id)}
                  className={`rounded-xl py-2 text-[11px] font-bold transition cursor-pointer ${
                    paymentMethod === pm.id
                      ? 'bg-amber-500 text-slate-950'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  {pm.label}
                </button>
              ))}
            </div>

            {paymentMethod !== 'credit' && (
              <div className="grid grid-cols-2 gap-2">
                <select
                  value={accountId || accounts[0]?.id || ''}
                  onChange={(e) => setAccountId(e.target.value)}
                  className="input-field !py-1.5 !text-xs"
                >
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.name}</option>
                  ))}
                </select>
                <input
                  value={paidOverride}
                  onChange={(e) => setPaidOverride(e.target.value)}
                  placeholder={`پرداختی (خالی = کل ${grandTotal.toLocaleString()})`}
                  className="input-field tnum !py-1.5 !text-xs"
                  dir="ltr"
                />
              </div>
            )}
            <input
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder="یادداشت فاکتور (اختیاری)"
              className="input-field !py-1.5 !text-xs"
            />
          </div>
        </div>

        {/* Totals & Checkout CTA */}
        <div className="space-y-3 border-t border-[var(--border-subtle)] pt-3">
          <div className="space-y-1 text-xs">
            <div className="flex justify-between text-[var(--text-secondary)]">
              <span>جمع اقلام:</span>
              <span className="tnum font-semibold">{fmtMoney(subtotal, 'IRT', settings)}</span>
            </div>
            {invDisc > 0 && (
              <div className="flex justify-between text-emerald-400">
                <span>تخفیف:</span>
                <span className="tnum">-{fmtMoney(invDisc, 'IRT', settings)}</span>
              </div>
            )}
            {vatAmt > 0 && (
              <div className="flex justify-between text-[var(--text-secondary)]">
                <span>مالیات بر ارزش افزوده ({fmtDigits(vatRate, settings.persian_digits)}٪):</span>
                <span className="tnum">{fmtMoney(vatAmt, 'IRT', settings)}</span>
              </div>
            )}
            <div className="flex justify-between pt-1 text-base font-black text-amber-400">
              <span>مبلغ قابل پرداخت:</span>
              <span className="tnum">{fmtMoney(grandTotal, 'IRT', settings)}</span>
            </div>
            {cart.length > 0 && (
              <div className="flex justify-between text-[11px] text-emerald-400">
                <span>سود ناخالص تخمینی این فاکتور:</span>
                <span className="tnum font-bold">+{fmtMoney(estProfit, 'IRT', settings)}</span>
              </div>
            )}
          </div>

          <button
            disabled={cart.length === 0 || submitting}
            onClick={handleCheckout}
            className="flex w-full items-center justify-center gap-2 rounded-2xl bg-gradient-to-l from-amber-500 to-orange-500 py-3.5 text-sm font-black text-slate-950 shadow-xl shadow-amber-500/25 hover:opacity-95 transition cursor-pointer disabled:opacity-40"
          >
            <CreditCard className="h-4.5 w-4.5" />
            {submitting ? 'در حال ثبت فاکتور و کسر انبار...' : 'ثبت نهایی فروش و چاپ فیش'}
          </button>
        </div>
      </div>

      {/* Printable Thermal 80mm Receipt / Formal A4 Invoice Modal */}
      {receiptInvoice && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
          onClick={() => setReceiptInvoice(null)}
        >
          <div
            className={`surface-card print-only-area animate-in max-h-[90vh] overflow-y-auto ${
              receiptMode === 'thermal' ? 'w-full max-w-sm' : 'w-full max-w-3xl'
            }`}
            onClick={(e) => e.stopPropagation()}
          >
            <div className="no-print flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3">
              <div className="flex items-center gap-1.5">
                <button
                  onClick={() => setReceiptMode('thermal')}
                  className={`rounded-lg px-2.5 py-1 text-xs font-bold cursor-pointer ${
                    receiptMode === 'thermal' ? 'bg-amber-500 text-slate-950' : 'bg-[var(--bg-surface-2)]'
                  }`}
                >
                  فیش ۸۰mm
                </button>
                <button
                  onClick={() => setReceiptMode('a4')}
                  className={`rounded-lg px-2.5 py-1 text-xs font-bold cursor-pointer ${
                    receiptMode === 'a4' ? 'bg-amber-500 text-slate-950' : 'bg-[var(--bg-surface-2)]'
                  }`}
                >
                  فاکتور رسمی A4
                </button>
              </div>
              <div className="flex items-center gap-1.5">
                <button onClick={() => window.print()} className="btn-primary !py-1.5 !text-xs">
                  <Printer className="h-3.5 w-3.5" />
                  چاپ
                </button>
                <button onClick={() => setReceiptInvoice(null)} className="p-1.5 cursor-pointer">
                  <X className="h-4 w-4" />
                </button>
              </div>
            </div>

            <div className="p-5 space-y-4 text-xs">
              <div className="text-center border-b border-dashed border-[var(--border-strong)] pb-3">
                <div className="text-base font-black">{settings.business_name || 'فروشگاه نِرو بیزینس'}</div>
                {settings.business_address && (
                  <div className="mt-0.5 text-[10px] text-[var(--text-muted)]">{settings.business_address}</div>
                )}
                <div className="tnum mt-1 text-[11px] text-[var(--text-secondary)]">
                  شماره فاکتور: <b className="font-mono">{receiptInvoice.invoice_number}</b> • تاریخ:{' '}
                  {fmtDigits(receiptInvoice.jalali_issue_date, settings.persian_digits)}
                </div>
                <div className="mt-0.5 text-[11px]">مشتری: <b>{receiptInvoice.party_name}</b></div>
              </div>

              <table className="w-full text-right text-[11px]">
                <thead className="border-b border-[var(--border-subtle)] text-[var(--text-muted)]">
                  <tr>
                    <th className="py-1.5">کالا</th>
                    <th className="py-1.5">تعداد</th>
                    <th className="py-1.5">فی</th>
                    <th className="py-1.5">جمع</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]/50">
                  {receiptInvoice.items.map((it, i) => (
                    <tr key={i}>
                      <td className="py-1.5 font-medium">{it.name}</td>
                      <td className="tnum py-1.5">{fmtDigits(it.quantity, settings.persian_digits)}</td>
                      <td className="tnum py-1.5">{fmtMoney(it.unit_price, 'IRT', settings)}</td>
                      <td className="tnum py-1.5 font-bold">{fmtMoney(it.line_total ?? it.quantity * it.unit_price, 'IRT', settings)}</td>
                    </tr>
                  ))}
                </tbody>
              </table>

              <div className="space-y-1 border-t border-dashed border-[var(--border-strong)] pt-3">
                <div className="flex justify-between">
                  <span>جمع جزء:</span>
                  <span className="tnum">{fmtMoney(receiptInvoice.subtotal, 'IRT', settings)}</span>
                </div>
                {receiptInvoice.discount > 0 && (
                  <div className="flex justify-between text-emerald-400">
                    <span>تخفیف:</span>
                    <span className="tnum">-{fmtMoney(receiptInvoice.discount, 'IRT', settings)}</span>
                  </div>
                )}
                {receiptInvoice.vat_amount > 0 && (
                  <div className="flex justify-between">
                    <span>مالیات ارزش افزوده ({fmtDigits(receiptInvoice.vat_percent, settings.persian_digits)}٪):</span>
                    <span className="tnum">{fmtMoney(receiptInvoice.vat_amount, 'IRT', settings)}</span>
                  </div>
                )}
                <div className="flex justify-between text-sm font-black pt-1">
                  <span>جمع کل قابل پرداخت:</span>
                  <span className="tnum text-amber-400">{fmtMoney(receiptInvoice.total, 'IRT', settings)}</span>
                </div>
                <div className="flex justify-between text-[11px] text-emerald-400">
                  <span className="flex items-center gap-1"><CheckCircle2 className="h-3 w-3" /> پرداخت‌شده:</span>
                  <span className="tnum font-bold">{fmtMoney(receiptInvoice.paid_amount, 'IRT', settings)}</span>
                </div>
                {receiptInvoice.remaining_amount > 0 && (
                  <div className="flex justify-between text-[11px] font-bold text-rose-400">
                    <span>مانده نسیه:</span>
                    <span className="tnum">{fmtMoney(receiptInvoice.remaining_amount, 'IRT', settings)}</span>
                  </div>
                )}
              </div>

              <div className="pt-2 text-center text-[10px] text-[var(--text-muted)]">
                با تشکر از خرید شما — صادر شده با نِرو بیزینس (Nero Business)
              </div>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
