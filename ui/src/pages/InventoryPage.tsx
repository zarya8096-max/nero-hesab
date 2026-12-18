import React, { useMemo, useState } from 'react';
import {
  AlertTriangle,
  ArrowDownUp,
  History,
  Package,
  Plus,
  Search,
  ShoppingBag,
  Trash2,
  X,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { InventoryOptimizationReport, Product, StockMovement } from '../lib/types';

export const InventoryPage: React.FC = () => {
  const { products, parties, accounts, settings, refreshAll, pushToast } = useApp();
  const [search, setSearch] = useState('');
  const [filter, setFilter] = useState<'all' | 'low' | 'service'>('all');

  // Create Product Modal
  const [prodModal, setProdModal] = useState(false);
  const [pName, setPName] = useState('');
  const [pSku, setPSku] = useState('');
  const [pBarcode, setPBarcode] = useState('');
  const [pCat, setPCat] = useState('عمومی');
  const [pUnit, setPUnit] = useState('عدد');
  const [pBuy, setPBuy] = useState('');
  const [pSell, setPSell] = useState('');
  const [pStock, setPStock] = useState('0');
  const [pMin, setPMin] = useState('5');
  const [pService, setPService] = useState(false);

  // Stock Adjust Modal
  const [adjTarget, setAdjTarget] = useState<Product | null>(null);
  const [adjDelta, setAdjDelta] = useState('');
  const [adjNotes, setAdjNotes] = useState('');

  // Stock Card (کاردکس انبار) Modal
  const [cardTarget, setCardTarget] = useState<Product | null>(null);
  const [movements, setMovements] = useState<StockMovement[]>([]);

  // Purchase Invoice Modal
  const [buyModal, setBuyModal] = useState(false);
  const [buyPartyId, setBuyPartyId] = useState('');
  const [buyProdId, setBuyProdId] = useState('');
  const [buyQty, setBuyQty] = useState('10');
  const [buyPrice, setBuyPrice] = useState('');
  const [buyPaid, setBuyPaid] = useState('');
  const [buyAccId, setBuyAccId] = useState(accounts[0]?.id ?? '');

  const filtered = useMemo(() => {
    const q = search.trim().toLowerCase();
    return products.filter((p) => {
      if (filter === 'low' && !p.is_low_stock) return false;
      if (filter === 'service' && !p.is_service) return false;
      if (!q) return true;
      return (
        p.name.toLowerCase().includes(q) ||
        p.sku.toLowerCase().includes(q) ||
        (p.barcode ?? '').toLowerCase().includes(q) ||
        p.category.toLowerCase().includes(q)
      );
    });
  }, [products, search, filter]);

  const totalCost = products.reduce((s, p) => s + p.stock_value_cost, 0);
  const totalRetail = products
    .filter((p) => !p.is_service && p.stock_qty > 0)
    .reduce((s, p) => s + p.stock_qty * p.sell_price, 0);
  const lowCount = products.filter((p) => p.is_low_stock).length;
  // Iranian Accounting Standard 8 (LCNRV): check if any physical SKU has avg_cost > sell_price
  const lcnrvBreachItems = products.filter((p) => !p.is_service && p.stock_qty > 0 && p.sell_price > 0 && p.avg_cost > p.sell_price + 0.5);
  const lcnrvLossTotal = lcnrvBreachItems.reduce((s, p) => s + (p.avg_cost - p.sell_price) * p.stock_qty, 0);
  const [postingLcnrv, setPostingLcnrv] = useState(false);

  // v4.2.0 ABC / EOQ / Dynamic ROP Quantitative Optimizer
  const [optOpen, setOptOpen] = useState(false);
  const [optReport, setOptReport] = useState<InventoryOptimizationReport | null>(null);
  const [optLoading, setOptLoading] = useState(false);

  const toggleOptimizer = async () => {
    if (optOpen) {
      setOptOpen(false);
      return;
    }
    setOptOpen(true);
    setOptLoading(true);
    try {
      setOptReport(await api.getInventoryOptimization(7));
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ناموفق', 'error');
    } finally {
      setOptLoading(false);
    }
  };

  const handlePostLcnrv = async () => {
    setPostingLcnrv(true);
    try {
      const res = await api.postInventoryLcnrv();
      pushToast(
        res.adjustment_posted_irt !== 0 ? 'سند کاهش ارزش موجودی (استاندارد ۸) ثبت شد' : 'ذخیره کاهش ارزش به‌روز است',
        res.adjustment_posted_irt !== 0
          ? `مبلغ تعدیل: ${fmtMoney(res.adjustment_posted_irt, 'IRT', settings)}`
          : 'ذخیره قبلی دقیقاً مطابق خالص ارزش فروش است',
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت سند کاهش ارزش ناموفق بود', 'error');
    } finally {
      setPostingLcnrv(false);
    }
  };

  const openStockCard = async (p: Product) => {
    setCardTarget(p);
    const list = await api.listStockMovements(p.id, 60);
    setMovements(list);
  };

  const handleCreateProduct = async (e: React.FormEvent) => {
    e.preventDefault();
    const sell = Number(toLatinDigits(pSell).replace(/,/g, '')) || 0;
    const buy = Number(toLatinDigits(pBuy).replace(/,/g, '')) || 0;
    const stock = Number(toLatinDigits(pStock).replace(/,/g, '')) || 0;
    const min = Number(toLatinDigits(pMin).replace(/,/g, '')) || 5;
    if (!pName.trim() || sell < 0) return;
    await api.createProduct({
      name: pName.trim(),
      sku: pSku.trim() || undefined,
      barcode: pBarcode.trim() || undefined,
      category: pCat.trim() || 'عمومی',
      unit: pUnit.trim() || 'عدد',
      buy_price: buy,
      sell_price: sell,
      stock_qty: pService ? 0 : stock,
      min_stock_alert: min,
      is_service: pService,
    });
    setProdModal(false);
    setPName('');
    setPSku('');
    setPBarcode('');
    setPBuy('');
    setPSell('');
    setPStock('0');
    pushToast('کالای جدید در انبار ثبت شد', pName.trim(), 'success');
    await refreshAll();
  };

  const handleAdjustStock = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!adjTarget) return;
    const delta = Number(toLatinDigits(adjDelta).replace(/,/g, ''));
    if (!delta) return;
    await api.adjustStock({
      product_id: adjTarget.id,
      qty_delta: delta,
      notes: adjNotes.trim() || 'تعدیل دستی انبارگردانی',
    });
    pushToast('موجودی انبار بروز شد', `${adjTarget.name} (${delta > 0 ? '+' : ''}${delta})`, 'success');
    setAdjTarget(null);
    setAdjDelta('');
    setAdjNotes('');
    await refreshAll();
  };

  const handleCreatePurchase = async (e: React.FormEvent) => {
    e.preventDefault();
    const prod = products.find((p) => p.id === buyProdId);
    const qty = Number(toLatinDigits(buyQty).replace(/,/g, '')) || 0;
    const price = Number(toLatinDigits(buyPrice).replace(/,/g, '')) || 0;
    if (!prod || qty <= 0 || price <= 0) return;
    const paid = buyPaid.trim() !== '' ? Number(toLatinDigits(buyPaid).replace(/,/g, '')) || 0 : undefined;
    await api.createBusinessInvoice({
      kind: 'purchase',
      party_id: buyPartyId || undefined,
      items: [
        {
          product_id: prod.id,
          name: prod.name,
          unit: prod.unit,
          quantity: qty,
          unit_price: price,
        },
      ],
      vat_percent: settings.default_vat_percent ?? 10,
      paid_amount: paid,
      payment_method: 'transfer',
      account_id: buyAccId || accounts[0]?.id,
    });
    setBuyModal(false);
    setBuyPrice('');
    setBuyPaid('');
    pushToast('فاکتور خرید ثبت شد', `موجودی و بهای میانگین موزون «${prod.name}» به‌روزرسانی شد`, 'success');
    await refreshAll();
  };

  const suppliers = parties.filter((p) => p.kind === 'supplier' || p.kind === 'both');

  return (
    <div className="animate-in space-y-5 pb-8">
      {/* Top KPI Summary */}
      <div className="grid grid-cols-1 gap-4 sm:grid-cols-4">
        <div className="surface-card p-4">
          <div className="text-xs text-[var(--text-muted)]">تعداد کالاها و خدمات</div>
          <div className="tnum mt-1 text-2xl font-black">{fmtDigits(products.length, settings.persian_digits)}</div>
        </div>
        <div className="surface-card p-4">
          <div className="text-xs text-[var(--text-muted)]">ارزش انبار (بهای میانگین)</div>
          <div className="tnum mt-1 text-xl font-black text-amber-400">{fmtMoney(totalCost, 'IRT', settings)}</div>
        </div>
        <div className="surface-card p-4">
          <div className="text-xs text-[var(--text-muted)]">ارزش کل به قیمت فروش</div>
          <div className="tnum mt-1 text-xl font-black text-emerald-400">{fmtMoney(totalRetail, 'IRT', settings)}</div>
        </div>
        <div className="surface-card p-4">
          <div className="text-xs text-[var(--text-muted)]">کالاهای کم‌موجودی</div>
          <div className={`tnum mt-1 text-2xl font-black ${lowCount > 0 ? 'text-rose-400' : 'text-emerald-400'}`}>
            {fmtDigits(lowCount, settings.persian_digits)}
          </div>
        </div>
      </div>

      {/* Standard 8 (LCNRV) Banner — ONLY visible if an item actually has avg_cost > sell_price (zero clutter otherwise!) */}
      {lcnrvBreachItems.length > 0 && (
        <div className="surface-card flex flex-wrap items-center justify-between gap-3 border-amber-500/35 bg-amber-500/[0.06] p-4">
          <div className="flex items-start gap-2.5 text-xs">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
            <div>
              <div className="font-black text-amber-400">
                هشدار استاندارد حسابداری شماره ۸ (اقل بهای تمام‌شده و خالص ارزش فروش — LCNRV)
              </div>
              <div className="mt-0.5 text-[var(--text-secondary)]">
                {fmtDigits(lcnrvBreachItems.length, settings.persian_digits)} قلم کالا قیمت فروش پایین‌تر از بهای میانگین دارند (کاهش ارزش برآوردی:{' '}
                <strong className="tnum text-amber-300">{fmtMoney(lcnrvLossTotal, 'IRT', settings)}</strong>).
              </div>
            </div>
          </div>
          <button disabled={postingLcnrv} onClick={handlePostLcnrv} className="btn-primary !py-2 !text-xs">
            {postingLcnrv ? 'در حال ثبت...' : 'ثبت سند ذخیره کاهش ارزش (۱۳۹۰)'}
          </button>
        </div>
      )}

      {/* Filter Bar & Actions */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap items-center gap-2 flex-1 min-w-[260px]">
          <div className="relative flex-1 max-w-sm">
            <Search className="pointer-events-none absolute right-3 top-1/2 h-4 w-4 -translate-y-1/2 text-[var(--text-muted)]" />
            <input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="جستجو بر اساس نام، بارکد یا SKU..."
              className="input-field !pr-9 !py-2 !text-xs"
            />
          </div>
          <div className="flex gap-1 rounded-xl bg-[var(--bg-surface-2)] p-1">
            {[
              { id: 'all' as const, label: 'همه' },
              { id: 'low' as const, label: `کم‌موجودی (${fmtDigits(lowCount, settings.persian_digits)})` },
              { id: 'service' as const, label: 'خدمات' },
            ].map((f) => (
              <button
                key={f.id}
                onClick={() => setFilter(f.id)}
                className={`rounded-lg px-2.5 py-1 text-xs font-bold cursor-pointer ${
                  filter === f.id ? 'bg-amber-500 text-slate-950' : 'text-[var(--text-secondary)]'
                }`}
              >
                {f.label}
              </button>
            ))}
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            onClick={() => {
              const firstPhys = products.find((p) => !p.is_service);
              setBuyProdId(firstPhys?.id ?? '');
              setBuyPrice(String(firstPhys?.buy_price ?? ''));
              setBuyPartyId(suppliers[0]?.id ?? '');
              setBuyAccId(accounts[0]?.id ?? '');
              setBuyModal(true);
            }}
            className="btn-ghost !py-2 !text-xs border-indigo-500/35 text-indigo-400"
          >
            <ShoppingBag className="h-3.5 w-3.5" />
            ثبت فاکتور خرید (شارژ انبار)
          </button>
          <button onClick={() => setProdModal(true)} className="btn-primary !py-2 !text-xs">
            <Plus className="h-4 w-4" />
            تعریف کالا / خدمت جدید
          </button>
          <button
            type="button"
            onClick={toggleOptimizer}
            className={`btn-ghost !py-2 !text-xs ${optOpen ? 'border-amber-400 text-amber-400' : ''}`}
          >
            <ArrowDownUp className="h-3.5 w-3.5 text-amber-400" />
            بهینه‌ساز انبار (ABC / EOQ)
          </button>
        </div>
      </div>

      {/* v4.2.0 Quantitative ABC / EOQ / Dynamic ROP / Dead Stock Optimizer */}
      {optOpen && (
        <div className="surface-card animate-in p-5 space-y-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h3 className="text-sm font-black">بهینه‌ساز علمی موجودی انبار (ABC + نقطه سفارش پویا + EOQ)</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                بر اساس سرعت فروش ۶۰ روزه، ذخیره احتیاطی ۹۵٪ (Safety Stock) و هزینه نگهداری کالا
              </p>
            </div>
            {optReport && (
              <div className="tnum flex flex-wrap gap-2 text-[11px] font-bold">
                <span className="rounded-lg bg-emerald-500/15 px-2.5 py-1 text-emerald-400">
                  دسته A: {fmtDigits(optReport.class_a_count, settings.persian_digits)}
                </span>
                <span className="rounded-lg bg-amber-500/15 px-2.5 py-1 text-amber-400">
                  سفارش فوری: {fmtDigits(optReport.reorder_urgent_count, settings.persian_digits)}
                </span>
                {optReport.dead_stock_count > 0 && (
                  <span className="rounded-lg bg-rose-500/15 px-2.5 py-1 text-rose-400">
                    سرمایه راکد: {fmtMoney(optReport.dead_stock_capital_irt, 'IRT', settings)}
                  </span>
                )}
              </div>
            )}
          </div>
          {optLoading ? (
            <div className="py-6 text-center text-xs text-[var(--text-muted)]">در حال محاسبه ماتریس ABC و EOQ...</div>
          ) : optReport ? (
            <div className="overflow-x-auto">
              <table className="w-full text-right text-xs">
                <thead className="bg-[var(--bg-surface-2)] text-[10px] text-[var(--text-muted)]">
                  <tr>
                    <th className="px-3 py-2">کالا</th>
                    <th className="px-3 py-2">کلاس ABC</th>
                    <th className="px-3 py-2">فروش ۶۰ روز</th>
                    <th className="px-3 py-2">دوام موجودی</th>
                    <th className="px-3 py-2">نقطه سفارش (ROP)</th>
                    <th className="px-3 py-2">تیراژ بهینه (EOQ)</th>
                    <th className="px-3 py-2">وضعیت و پیشنهاد</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {optReport.items.slice(0, 15).map((r) => (
                    <tr key={r.product_id}>
                      <td className="px-3 py-2 font-bold">{r.name}</td>
                      <td className="px-3 py-2">
                        <span
                          className={`rounded-md px-2 py-0.5 text-[10px] font-black ${
                            r.abc_class === 'A'
                              ? 'bg-emerald-500/20 text-emerald-400'
                              : r.abc_class === 'B'
                              ? 'bg-indigo-500/20 text-indigo-300'
                              : 'bg-slate-500/20 text-slate-400'
                          }`}
                        >
                          {r.abc_class}
                        </span>
                      </td>
                      <td className="tnum px-3 py-2">{fmtDigits(r.units_sold_60d, settings.persian_digits)}</td>
                      <td className="tnum px-3 py-2">
                        {r.days_of_stock_left != null ? `${fmtDigits(r.days_of_stock_left, settings.persian_digits)} روز` : '—'}
                      </td>
                      <td className="tnum px-3 py-2">{fmtDigits(r.reorder_point_qty, settings.persian_digits)}</td>
                      <td className="tnum px-3 py-2 text-indigo-300">{fmtDigits(r.eoq_qty, settings.persian_digits)}</td>
                      <td className="px-3 py-2">
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                            r.status === 'reorder_now'
                              ? 'bg-rose-500/20 text-rose-400'
                              : r.status === 'dead_stock'
                              ? 'bg-amber-500/20 text-amber-400'
                              : 'bg-emerald-500/15 text-emerald-400'
                          }`}
                        >
                          {r.status_fa}
                          {r.suggested_order_qty > 0 ? ` (+${fmtDigits(r.suggested_order_qty, settings.persian_digits)})` : ''}
                        </span>
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ) : null}
        </div>
      )}

      {/* Inventory Table */}
      <div className="surface-card overflow-x-auto">
        <table className="w-full text-right text-xs">
          <thead className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/70 text-[11px] text-[var(--text-muted)]">
            <tr>
              <th className="px-4 py-3">کد / بارکد</th>
              <th className="px-4 py-3">نام کالا و دسته</th>
              <th className="px-4 py-3">بهای میانگین (WAC)</th>
              <th className="px-4 py-3">قیمت فروش</th>
              <th className="px-4 py-3">سود واحد</th>
              <th className="px-4 py-3">موجودی انبار</th>
              <th className="px-4 py-3">عملیات</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-[var(--border-subtle)]">
            {filtered.map((p) => (
              <tr key={p.id} className="hover:bg-[var(--bg-surface-2)]/30">
                <td className="px-4 py-3 font-mono text-[11px]" dir="ltr">
                  <div className="font-bold text-indigo-400">{p.sku}</div>
                  {p.barcode && <div className="text-[10px] text-[var(--text-muted)]">{p.barcode}</div>}
                </td>
                <td className="px-4 py-3">
                  <div className="font-bold">{p.name}</div>
                  <div className="text-[10px] text-[var(--text-muted)]">{p.category}</div>
                </td>
                <td className="tnum px-4 py-3">{fmtMoney(p.avg_cost || p.buy_price, 'IRT', settings)}</td>
                <td className="tnum px-4 py-3 font-bold text-amber-400">{fmtMoney(p.sell_price, 'IRT', settings)}</td>
                <td className="tnum px-4 py-3 text-emerald-400 font-bold">
                  {fmtMoney(p.profit_per_unit, 'IRT', settings)}
                  <span className="mr-1 text-[10px] text-[var(--text-muted)]">
                    ({fmtDigits(p.margin_percent, settings.persian_digits)}٪)
                  </span>
                </td>
                <td className="tnum px-4 py-3">
                  {p.is_service ? (
                    <span className="rounded-full bg-indigo-500/15 px-2.5 py-0.5 text-[10px] font-bold text-indigo-400">
                      خدمت
                    </span>
                  ) : (
                    <span
                      className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold ${
                        p.is_low_stock
                          ? 'bg-rose-500/15 text-rose-400'
                          : 'bg-emerald-500/15 text-emerald-400'
                      }`}
                    >
                      {p.is_low_stock && <AlertTriangle className="h-3 w-3" />}
                      {fmtDigits(p.stock_qty, settings.persian_digits)} {p.unit}
                    </span>
                  )}
                </td>
                <td className="px-4 py-3">
                  <div className="flex items-center gap-1.5">
                    {!p.is_service && (
                      <>
                        <button
                          onClick={() => openStockCard(p)}
                          className="btn-ghost !px-2 !py-1 !text-[11px]"
                          title="کاردکس ورود و خروج انبار"
                        >
                          <History className="h-3.5 w-3.5 text-indigo-400" />
                          کاردکس
                        </button>
                        <button
                          onClick={() => setAdjTarget(p)}
                          className="btn-ghost !px-2 !py-1 !text-[11px]"
                          title="تعدیل دستی انبار"
                        >
                          <ArrowDownUp className="h-3.5 w-3.5 text-amber-400" />
                          تعدیل
                        </button>
                      </>
                    )}
                    <button
                      onClick={async () => {
                        if (!confirm(`کالای «${p.name}» از انبار آرشیو/حذف شود؟`)) return;
                        await api.deleteProduct(p.id);
                        pushToast('حذف شد', p.name, 'info');
                        await refreshAll();
                      }}
                      className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </td>
              </tr>
            ))}
          </tbody>
        </table>
      </div>

      {/* Create Product Modal */}
      {prodModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setProdModal(false)}>
          <div className="surface-card animate-in w-full max-w-lg p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2"><Package className="h-4.5 w-4.5 text-amber-400" /><h3 className="text-sm font-black">تعریف کالا یا خدمت جدید</h3></div>
              <button onClick={() => setProdModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateProduct} className="space-y-3">
              <input required value={pName} onChange={(e) => setPName(e.target.value)} placeholder="نام کالا یا خدمت *" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input value={pSku} onChange={(e) => setPSku(e.target.value)} placeholder="کد کالا / SKU (خودکار)" className="input-field font-mono text-xs" dir="ltr" />
                <input value={pBarcode} onChange={(e) => setPBarcode(e.target.value)} placeholder="بارکد (اختیاری)" className="input-field font-mono text-xs" dir="ltr" />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <input value={pCat} onChange={(e) => setPCat(e.target.value)} placeholder="دسته‌بندی (مثلاً دیجیتال)" className="input-field" />
                <input value={pUnit} onChange={(e) => setPUnit(e.target.value)} placeholder="واحد (عدد / کیلو / بسته)" className="input-field" />
              </div>
              <div className="grid grid-cols-2 gap-2">
                <input value={pBuy} onChange={(e) => setPBuy(e.target.value)} placeholder="قیمت خرید (تومان)" className="input-field tnum" dir="ltr" />
                <input required value={pSell} onChange={(e) => setPSell(e.target.value)} placeholder="قیمت فروش (تومان) *" className="input-field tnum font-bold" dir="ltr" />
              </div>
              <label className="flex items-center gap-2 text-xs cursor-pointer">
                <input type="checkbox" checked={pService} onChange={(e) => setPService(e.target.checked)} className="accent-indigo-500" />
                این مورد «خدمت» است (بدون نیاز به شمارش موجودی انبار)
              </label>
              {!pService && (
                <div className="grid grid-cols-2 gap-2">
                  <input value={pStock} onChange={(e) => setPStock(e.target.value)} placeholder="موجودی اول دوره" className="input-field tnum" dir="ltr" />
                  <input value={pMin} onChange={(e) => setPMin(e.target.value)} placeholder="حداقل هشدار موجودی" className="input-field tnum" dir="ltr" />
                </div>
              )}
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setProdModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت کالا</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Stock Adjustment Modal */}
      {adjTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setAdjTarget(null)}>
          <div className="surface-card animate-in w-full max-w-sm p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">تعدیل موجودی «{adjTarget.name}»</h3>
            <p className="tnum text-xs text-[var(--text-muted)]">
              موجودی فعلی: {fmtDigits(adjTarget.stock_qty, settings.persian_digits)} {adjTarget.unit}
            </p>
            <form onSubmit={handleAdjustStock} className="space-y-3">
              <input
                required
                value={adjDelta}
                onChange={(e) => setAdjDelta(e.target.value)}
                placeholder="تغییر تعداد (مثلاً +5 یا -2)"
                className="input-field tnum font-bold"
                dir="ltr"
              />
              <input value={adjNotes} onChange={(e) => setAdjNotes(e.target.value)} placeholder="دلیل (انبارگردانی / ضایعات / هدیه)" className="input-field text-xs" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setAdjTarget(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">اعمال تعدیل</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Stock Card (کاردکس انبار) Modal */}
      {cardTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setCardTarget(null)}>
          <div className="surface-card animate-in max-h-[85vh] w-full max-w-2xl overflow-y-auto p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <div>
                <h3 className="text-sm font-black">کاردکس گردش انبار: {cardTarget.name}</h3>
                <p className="tnum text-[11px] text-[var(--text-muted)]">
                  موجودی فعلی: {fmtDigits(cardTarget.stock_qty, settings.persian_digits)} {cardTarget.unit} • بهای میانگین:{' '}
                  {fmtMoney(cardTarget.avg_cost || cardTarget.buy_price, 'IRT', settings)}
                </p>
              </div>
              <button onClick={() => setCardTarget(null)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <div className="space-y-2">
              {movements.map((m) => (
                <div key={m.id} className="surface-inset flex items-center justify-between p-3 text-xs">
                  <div>
                    <div className="font-bold">
                      {m.kind === 'in_purchase'
                        ? 'ورود از فاکتور خرید'
                        : m.kind === 'out_sale'
                        ? 'خروج بابت فروش'
                        : m.kind === 'return_in'
                        ? 'ورود برگشت از فروش'
                        : m.kind === 'opening'
                        ? 'موجودی اول دوره'
                        : 'تعدیل انبارگردانی'}
                    </div>
                    <div className="tnum text-[10px] text-[var(--text-muted)]">
                      {fmtDigits(m.jalali_date, settings.persian_digits)} {m.notes ? `• ${m.notes}` : ''}
                    </div>
                  </div>
                  <div className="text-left">
                    <div className={`tnum font-black ${m.qty_delta >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
                      {m.qty_delta >= 0 ? '+' : ''}
                      {fmtDigits(m.qty_delta, settings.persian_digits)}
                    </div>
                    <div className="tnum text-[10px] text-[var(--text-muted)]">
                      مانده: {fmtDigits(m.balance_after, settings.persian_digits)}
                    </div>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* Supplier Purchase Invoice Modal */}
      {buyModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setBuyModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">ثبت فاکتور خرید از تأمین‌کننده</h3>
              <button onClick={() => setBuyModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreatePurchase} className="space-y-3">
              <select value={buyPartyId} onChange={(e) => setBuyPartyId(e.target.value)} className="input-field text-xs">
                <option value="">تأمین‌کننده نقدی</option>
                {suppliers.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
              </select>
              <select
                value={buyProdId}
                onChange={(e) => {
                  setBuyProdId(e.target.value);
                  const found = products.find((p) => p.id === e.target.value);
                  if (found) setBuyPrice(String(found.buy_price));
                }}
                className="input-field text-xs"
              >
                {products.filter((p) => !p.is_service).map((p) => (
                  <option key={p.id} value={p.id}>{p.name} (موجودی: {p.stock_qty})</option>
                ))}
              </select>
              <div className="grid grid-cols-2 gap-2">
                <input required value={buyQty} onChange={(e) => setBuyQty(e.target.value)} placeholder="تعداد خرید *" className="input-field tnum" dir="ltr" />
                <input required value={buyPrice} onChange={(e) => setBuyPrice(e.target.value)} placeholder="قیمت خرید واحد *" className="input-field tnum" dir="ltr" />
              </div>
              <select value={buyAccId} onChange={(e) => setBuyAccId(e.target.value)} className="input-field text-xs">
                {accounts.map((a) => <option key={a.id} value={a.id}>پرداخت از: {a.name}</option>)}
              </select>
              <input value={buyPaid} onChange={(e) => setBuyPaid(e.target.value)} placeholder="مبلغ پرداختی (خالی = پرداخت کامل، ۰ = نسیه)" className="input-field tnum text-xs" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setBuyModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت خرید و ورود به انبار</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
