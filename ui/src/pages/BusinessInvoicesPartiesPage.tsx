import React, { useEffect, useState } from 'react';
import {
  CheckCircle2,
  FileText,
  Phone,
  Plus,
  RotateCcw,
  Trash2,
  Users,
  X,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { BusinessInvoice, Party } from '../lib/types';

export const BusinessInvoicesPartiesPage: React.FC = () => {
  const { parties, accounts, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<'invoices' | 'parties'>('invoices');
  const [kindFilter, setKindFilter] = useState('all');
  const [invoices, setInvoices] = useState<BusinessInvoice[]>([]);

  // Pay remaining on Business Invoice
  const [payInv, setPayInv] = useState<BusinessInvoice | null>(null);
  const [payAmt, setPayAmt] = useState('');
  const [payAcc, setPayAcc] = useState(accounts[0]?.id ?? '');

  // Create Party Modal
  const [partyModal, setPartyModal] = useState(false);
  const [ptKind, setPtKind] = useState<'customer' | 'supplier' | 'both'>('customer');
  const [ptName, setPtName] = useState('');
  const [ptCompany, setPtCompany] = useState('');
  const [ptPhone, setPtPhone] = useState('');
  const [ptNationalId, setPtNationalId] = useState('');
  const [ptEconomicCode, setPtEconomicCode] = useState('');
  const [ptCredit, setPtCredit] = useState('0');

  // Issue Formal B2B Sale / Purchase Invoice Modal
  const [invModal, setInvModal] = useState(false);
  const [invKind, setInvKind] = useState<'sale' | 'purchase'>('sale');
  const [invPartyId, setInvPartyId] = useState('');
  const [invItemTitle, setInvItemTitle] = useState('');
  const [invItemQty, setInvItemQty] = useState('1');
  const [invItemPrice, setInvItemPrice] = useState('');
  const [invVatPct, setInvVatPct] = useState(String(settings.default_vat_percent ?? 10));
  const [invPaidAmt, setInvPaidAmt] = useState('');
  const [invAccId, setInvAccId] = useState(accounts[0]?.id ?? '');
  const [invNotes, setInvNotes] = useState('');

  // Settle Party Modal
  const [settleTarget, setSettleTarget] = useState<Party | null>(null);
  const [settleDir, setSettleDir] = useState<'receive' | 'pay'>('receive');
  const [settleAmt, setSettleAmt] = useState('');
  const [settleAcc, setSettleAcc] = useState(accounts[0]?.id ?? '');

  useEffect(() => {
    api.listBusinessInvoices(kindFilter, 120).then(setInvoices).catch(() => {});
  }, [kindFilter, refreshTrigger]);

  useEffect(() => {
    if (accounts.length > 0 && !payAcc) setPayAcc(accounts[0].id);
    if (accounts.length > 0 && !settleAcc) setSettleAcc(accounts[0].id);
    if (accounts.length > 0 && !invAccId) setInvAccId(accounts[0].id);
  }, [accounts, payAcc, settleAcc, invAccId]);

  const handlePayInvoice = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payInv || !payAcc) return;
    try {
      const amt = Number(toLatinDigits(payAmt).replace(/,/g, '')) || payInv.remaining_amount;
      await api.payBusinessInvoice(payInv.id, { account_id: payAcc, amount: amt });
      pushToast('تسویه فاکتور ثبت شد', `فاکتور ${payInv.invoice_number} بروزرسانی شد`, 'success');
      setPayInv(null);
      await refreshAll();
    } catch (err) {
      pushToast('خطا در تسویه فاکتور', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  const handleCreateInvoice = async (e: React.FormEvent) => {
    e.preventDefault();
    const qty = Number(toLatinDigits(invItemQty).replace(/,/g, '')) || 1;
    const price = Number(toLatinDigits(invItemPrice).replace(/,/g, '')) || 0;
    const vat = Number(toLatinDigits(invVatPct)) || 0;
    if (!invItemTitle.trim() || price <= 0) return;
    const paidVal = invPaidAmt.trim() === '' ? 0 : Number(toLatinDigits(invPaidAmt).replace(/,/g, '')) || 0;
    try {
      const created = await api.createBusinessInvoice({
        kind: invKind,
        party_id: invPartyId || undefined,
        items: [
          {
            name: invItemTitle.trim(),
            unit: 'مورد',
            quantity: qty,
            unit_price: price,
            discount: 0,
            vat_exempt: vat <= 0,
          },
        ],
        discount: 0,
        vat_percent: vat,
        paid_amount: paidVal,
        payment_method: paidVal > 0 ? 'transfer' : 'credit',
        account_id: paidVal > 0 ? invAccId || accounts[0]?.id : undefined,
        notes: invNotes.trim() || undefined,
      });
      pushToast('فاکتور رسمی صادر شد', `شماره ${created.invoice_number} با سند دوطرفه ثبت شد`, 'success');
      setInvModal(false);
      setInvItemTitle('');
      setInvItemPrice('');
      setInvPaidAmt('');
      setInvNotes('');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در صدور فاکتور', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  const handleReturnSale = async (inv: BusinessInvoice) => {
    if (!confirm(`آیا برای فاکتور فروش ${inv.invoice_number} سند «برگشت از فروش» صادر و کالاها به انبار برگردانده شوند؟`)) return;
    try {
      await api.createBusinessInvoice({
        kind: 'sale_return',
        party_id: inv.party_id || undefined,
        party_name: inv.party_name,
        items: inv.items.map((it) => ({
          product_id: it.product_id,
          name: it.name,
          unit: it.unit,
          quantity: it.quantity,
          unit_price: it.unit_price,
          discount: it.discount ?? 0,
          vat_exempt: it.vat_exempt ?? false,
        })),
        discount: inv.discount,
        vat_percent: inv.vat_percent,
        paid_amount: inv.paid_amount,
        payment_method: inv.payment_method,
        account_id: inv.account_id || accounts[0]?.id,
        notes: `برگشت از فاکتور ${inv.invoice_number}`,
      });
      pushToast('برگشت از فروش ثبت شد', 'موجودی کالاها بازگشت و سند دوطرفه صادر شد', 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت برگشت', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  const handleCreateParty = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ptName.trim()) return;
    try {
      await api.createParty({
        kind: ptKind,
        name: ptName.trim(),
        company: ptCompany.trim() || undefined,
        phone: ptPhone.trim() || undefined,
        national_id: ptNationalId.trim() || undefined,
        economic_code: ptEconomicCode.trim() || undefined,
        credit_limit_irt: Number(toLatinDigits(ptCredit).replace(/,/g, '')) || 0,
      });
      setPartyModal(false);
      setPtName('');
      setPtCompany('');
      setPtPhone('');
      setPtNationalId('');
      setPtEconomicCode('');
      setPtCredit('0');
      pushToast('طرف حساب جدید ثبت شد', ptName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت طرف حساب', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  const handleSettleParty = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!settleTarget || !settleAcc) return;
    const amt = Number(toLatinDigits(settleAmt).replace(/,/g, '')) || 0;
    if (amt <= 0) return;
    try {
      await api.settlePartyBalance(settleTarget.id, {
        direction: settleDir,
        amount_irt: amt,
        account_id: settleAcc,
      });
      pushToast('تسویه حساب اشخاص ثبت شد', `${settleTarget.name} • ${fmtMoney(amt, 'IRT', settings)}`, 'success');
      setSettleTarget(null);
      setSettleAmt('');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در تسویه حساب', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  return (
    <div className="animate-in space-y-5 pb-8">
      {/* Top Tabs */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          <button
            onClick={() => setTab('invoices')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'invoices' ? 'bg-amber-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <FileText className="h-3.5 w-3.5" />
            فاکتورهای خرید، فروش و مرجوعی ({fmtDigits(invoices.length, settings.persian_digits)})
          </button>
          <button
            onClick={() => setTab('parties')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'parties' ? 'bg-amber-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <Users className="h-3.5 w-3.5" />
            دفتر مشتریان و تأمین‌کنندگان ({fmtDigits(parties.length, settings.persian_digits)})
          </button>
        </div>

        {tab === 'invoices' ? (
          <div className="flex flex-wrap items-center gap-2">
            <select
              value={kindFilter}
              onChange={(e) => setKindFilter(e.target.value)}
              className="input-field !w-auto !py-1.5 !text-xs"
            >
              <option value="all">همه فاکتورها</option>
              <option value="sale">فاکتورهای فروش</option>
              <option value="purchase">فاکتورهای خرید</option>
              <option value="sale_return">برگشت از فروش</option>
            </select>
            <button onClick={() => setInvModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              صدور فاکتور رسمی جدید
            </button>
          </div>
        ) : (
          <button onClick={() => setPartyModal(true)} className="btn-primary !py-2 !text-xs">
            <Plus className="h-4 w-4" />
            مشتری / تأمین‌کننده جدید
          </button>
        )}
      </div>

      {/* TAB 1: COMMERCIAL INVOICES */}
      {tab === 'invoices' && (
        <div className="surface-card overflow-x-auto">
          <table className="w-full text-right text-xs">
            <thead className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/70 text-[11px] text-[var(--text-muted)]">
              <tr>
                <th className="px-4 py-3">شماره فاکتور</th>
                <th className="px-4 py-3">نوع / طرف حساب</th>
                <th className="px-4 py-3">تاریخ</th>
                <th className="px-4 py-3">جمع کل (با VAT)</th>
                <th className="px-4 py-3">سود ناخالص</th>
                <th className="px-4 py-3">مانده</th>
                <th className="px-4 py-3">عملیات</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-[var(--border-subtle)]">
              {invoices.map((inv) => (
                <tr key={inv.id} className="hover:bg-[var(--bg-surface-2)]/30">
                  <td className="px-4 py-3 font-mono font-bold text-amber-400" dir="ltr">{inv.invoice_number}</td>
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-1.5">
                      <span
                        className={`rounded px-1.5 py-0.5 text-[10px] font-bold ${
                          inv.kind === 'sale'
                            ? 'bg-emerald-500/15 text-emerald-400'
                            : inv.kind === 'purchase'
                            ? 'bg-indigo-500/15 text-indigo-400'
                            : 'bg-rose-500/15 text-rose-400'
                        }`}
                      >
                        {inv.kind === 'sale' ? 'فروش' : inv.kind === 'purchase' ? 'خرید' : 'مرجوعی'}
                      </span>
                      <span className="font-bold">{inv.party_name}</span>
                    </div>
                  </td>
                  <td className="tnum px-4 py-3 text-[var(--text-secondary)]">
                    {fmtDigits(inv.jalali_issue_date, settings.persian_digits)}
                  </td>
                  <td className="tnum px-4 py-3 font-black">{fmtMoney(inv.total, 'IRT', settings)}</td>
                  <td className="tnum px-4 py-3 font-bold text-emerald-400">
                    {inv.kind === 'sale' ? fmtMoney(inv.gross_profit, 'IRT', settings) : '—'}
                  </td>
                  <td className="tnum px-4 py-3 font-bold text-amber-400">
                    {inv.remaining_amount > 0 ? fmtMoney(inv.remaining_amount, 'IRT', settings) : 'تسویه‌شده'}
                  </td>
                  <td className="px-4 py-3">
                    <div className="flex items-center gap-1.5">
                      {inv.remaining_amount > 0 && (
                        <button
                          onClick={() => {
                            setPayInv(inv);
                            setPayAmt(String(inv.remaining_amount));
                          }}
                          className="flex items-center gap-1 rounded-lg bg-emerald-500/15 px-2.5 py-1 text-[11px] font-bold text-emerald-400 hover:bg-emerald-500/25 cursor-pointer"
                        >
                          <CheckCircle2 className="h-3.5 w-3.5" />
                          تسویه
                        </button>
                      )}
                      {inv.kind === 'sale' && (
                        <button
                          onClick={() => handleReturnSale(inv)}
                          className="flex items-center gap-1 rounded-lg bg-rose-500/10 px-2 py-1 text-[11px] font-bold text-rose-400 hover:bg-rose-500/20 cursor-pointer"
                          title="ثبت برگشت از فروش و بازگشت به انبار"
                        >
                          <RotateCcw className="h-3 w-3" />
                          مرجوعی
                        </button>
                      )}
                    </div>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}

      {/* TAB 2: PARTIES (CUSTOMERS & SUPPLIERS) */}
      {tab === 'parties' && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {parties.map((p) => {
            const owesUs = p.balance_irt > 0;
            const weOwe = p.balance_irt < 0;
            return (
              <div key={p.id} className="surface-card surface-card-hover p-5 space-y-3.5">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <span
                        className={`rounded-md px-2 py-0.5 text-[10px] font-bold ${
                          p.kind === 'supplier'
                            ? 'bg-indigo-500/15 text-indigo-400'
                            : 'bg-amber-500/15 text-amber-400'
                        }`}
                      >
                        {p.kind === 'supplier' ? 'تأمین‌کننده' : p.kind === 'both' ? 'مشتری و تأمین‌کننده' : 'مشتری'}
                      </span>
                      <h3 className="text-sm font-bold">{p.name}</h3>
                    </div>
                    {p.company && <div className="mt-0.5 text-xs text-[var(--text-secondary)]">{p.company}</div>}
                    {p.phone && (
                      <div className="tnum mt-1 flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
                        <Phone className="h-3 w-3" />
                        <span dir="ltr">{p.phone}</span>
                      </div>
                    )}
                  </div>
                  <button
                    onClick={async () => {
                      if (!confirm(`طرف حساب «${p.name}» حذف شود؟`)) return;
                      await api.deleteParty(p.id);
                      pushToast('حذف شد', p.name, 'info');
                      await refreshAll();
                    }}
                    className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="surface-inset flex items-center justify-between p-3 text-xs">
                  <span className="text-[var(--text-muted)]">
                    {owesUs ? 'طلب ما (بدهکار):' : weOwe ? 'بدهی ما (بستانکار):' : 'وضعیت حساب:'}
                  </span>
                  <span
                    className={`tnum font-black ${
                      owesUs ? 'text-emerald-400' : weOwe ? 'text-rose-400' : 'text-[var(--text-muted)]'
                    }`}
                  >
                    {p.balance_irt === 0 ? 'تسویه کامل' : fmtMoney(Math.abs(p.balance_irt), 'IRT', settings)}
                  </span>
                </div>

                <div className="flex gap-2">
                  <button
                    onClick={() => {
                      setSettleTarget(p);
                      setSettleDir('receive');
                      setSettleAmt(p.balance_irt > 0 ? String(p.balance_irt) : '');
                    }}
                    className="btn-ghost flex-1 justify-center !py-1.5 !text-[11px] text-emerald-400"
                  >
                    دریافت وجه
                  </button>
                  <button
                    onClick={() => {
                      setSettleTarget(p);
                      setSettleDir('pay');
                      setSettleAmt(p.balance_irt < 0 ? String(Math.abs(p.balance_irt)) : '');
                    }}
                    className="btn-ghost flex-1 justify-center !py-1.5 !text-[11px] text-rose-400"
                  >
                    پرداخت وجه
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* Pay Invoice Modal */}
      {payInv && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setPayInv(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ثبت تسویه فاکتور {payInv.invoice_number}</h3>
            <form onSubmit={handlePayInvoice} className="space-y-3">
              <select value={payAcc} onChange={(e) => setPayAcc(e.target.value)} className="input-field text-xs">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <input required value={payAmt} onChange={(e) => setPayAmt(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setPayInv(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">تایید و ثبت سند</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Create Party Modal */}
      {partyModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setPartyModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">ثبت مشتری یا تأمین‌کننده جدید</h3>
              <button onClick={() => setPartyModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateParty} className="space-y-3">
              <div className="grid grid-cols-3 gap-1.5">
                {(['customer', 'supplier', 'both'] as const).map((k) => (
                  <button
                    key={k}
                    type="button"
                    onClick={() => setPtKind(k)}
                    className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${
                      ptKind === k ? 'bg-amber-500 text-slate-950' : 'bg-[var(--bg-surface-2)]'
                    }`}
                  >
                    {k === 'customer' ? 'مشتری' : k === 'supplier' ? 'تأمین‌کننده' : 'هر دو'}
                  </button>
                ))}
              </div>
              <input required value={ptName} onChange={(e) => setPtName(e.target.value)} placeholder="نام شخص یا شرکت *" className="input-field" />
              <input value={ptCompany} onChange={(e) => setPtCompany(e.target.value)} placeholder="نام شرکت / مجموعه" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input value={ptNationalId} onChange={(e) => setPtNationalId(e.target.value)} placeholder="شناسه ملی / کد ملی" className="input-field tnum" dir="ltr" />
                <input value={ptEconomicCode} onChange={(e) => setPtEconomicCode(e.target.value)} placeholder="کد اقتصادی" className="input-field tnum" dir="ltr" />
              </div>
              <input value={ptPhone} onChange={(e) => setPtPhone(e.target.value)} placeholder="شماره تماس" className="input-field" dir="ltr" />
              <input value={ptCredit} onChange={(e) => setPtCredit(e.target.value)} placeholder="سقف اعتبار نسیه (تومان — اختیاری)" className="input-field tnum" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setPartyModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Create Formal B2B Sale/Purchase Invoice Modal */}
      {invModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setInvModal(false)}>
          <div className="surface-card animate-in w-full max-w-lg p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">صدور فاکتور رسمی فروش / خرید (همراه با VAT و سند دوطرفه)</h3>
              <button onClick={() => setInvModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateInvoice} className="space-y-3">
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => setInvKind('sale')}
                  className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${invKind === 'sale' ? 'bg-emerald-500 text-white' : 'bg-[var(--bg-surface-2)]'}`}
                >
                  فاکتور فروش رسمی (درآمد)
                </button>
                <button
                  type="button"
                  onClick={() => setInvKind('purchase')}
                  className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${invKind === 'purchase' ? 'bg-amber-500 text-slate-950' : 'bg-[var(--bg-surface-2)]'}`}
                >
                  فاکتور خرید رسمی (هزینه/تأمین)
                </button>
              </div>
              <select value={invPartyId} onChange={(e) => setInvPartyId(e.target.value)} className="input-field text-xs">
                <option value="">انتخاب طرف حساب حقوقی / مشتری (اختیاری)</option>
                {parties.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name} {p.economic_code ? `(${p.economic_code})` : ''}
                  </option>
                ))}
              </select>
              <input
                required
                value={invItemTitle}
                onChange={(e) => setInvItemTitle(e.target.value)}
                placeholder="شرح کالا / قرارداد / خدمات رسمی *"
                className="input-field"
              />
              <div className="grid grid-cols-3 gap-2">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">تعداد</label>
                  <input value={invItemQty} onChange={(e) => setInvItemQty(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">مبلغ واحد (تومان)</label>
                  <input required value={invItemPrice} onChange={(e) => setInvItemPrice(e.target.value)} placeholder="100000000" className="input-field tnum font-bold" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">ارزش افزوده (٪)</label>
                  <input value={invVatPct} onChange={(e) => setInvVatPct(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">مبلغ دریافتی/پرداختی فعلی (۰ = نسیه)</label>
                  <input value={invPaidAmt} onChange={(e) => setInvPaidAmt(e.target.value)} placeholder="0" className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">حساب بانکی مرتبط</label>
                  <select value={invAccId} onChange={(e) => setInvAccId(e.target.value)} className="input-field text-xs">
                    {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                  </select>
                </div>
              </div>
              <input value={invNotes} onChange={(e) => setInvNotes(e.target.value)} placeholder="توضیحات / شماره قرارداد (اختیاری)" className="input-field" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setInvModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">صدور فاکتور و ثبت سند دوطرفه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Settle Party Modal */}
      {settleTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setSettleTarget(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">
              {settleDir === 'receive' ? `دریافت وجه از ${settleTarget.name}` : `پرداخت وجه به ${settleTarget.name}`}
            </h3>
            <form onSubmit={handleSettleParty} className="space-y-3">
              <select value={settleAcc} onChange={(e) => setSettleAcc(e.target.value)} className="input-field text-xs">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <input required value={settleAmt} onChange={(e) => setSettleAmt(e.target.value)} placeholder="مبلغ به تومان *" className="input-field tnum font-bold" dir="ltr" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setSettleTarget(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت تسویه و سند دوطرفه</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
