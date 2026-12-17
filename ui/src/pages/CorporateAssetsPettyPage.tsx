import React, { useEffect, useState } from 'react';
import {
  Check,
  HardDrive,
  Plus,
  RefreshCw,
  Trash2,
  TrendingDown,
  Wallet,
  X,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { FixedAsset, PettyCashFund, PettyCashVoucher } from '../lib/types';

export const CorporateAssetsPettyPage: React.FC = () => {
  const { accounts, costCenters, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<'petty' | 'assets'>('petty');
  const [assets, setAssets] = useState<FixedAsset[]>([]);
  const [funds, setFunds] = useState<PettyCashFund[]>([]);
  const [vouchers, setVouchers] = useState<PettyCashVoucher[]>([]);
  const [deprRunning, setDeprRunning] = useState(false);

  // New Asset Modal
  const [assetModal, setAssetModal] = useState(false);
  const [aName, setAName] = useState('');
  const [aCat, setACat] = useState('تجهیزات اداری و IT');
  const [aCcId, setACcId] = useState('');
  const [aCost, setACost] = useState('');
  const [aSalvage, setASalvage] = useState('0');
  const [aLife, setALife] = useState('60');
  const [aMethod, setAMethod] = useState<'straight_line' | 'declining_balance'>('straight_line');
  const [aAccId, setAAccId] = useState('');

  // New Petty Cash Fund Modal
  const [fundModal, setFundModal] = useState(false);
  const [fName, setFName] = useState('');
  const [fCustodian, setFCustodian] = useState('');
  const [fCcId, setFCcId] = useState('');
  const [fLimit, setFLimit] = useState('25000000');
  const [fInit, setFInit] = useState('20000000');
  const [fSrcAcc, setFSrcAcc] = useState('');

  // Replenish Modal
  const [replFund, setReplFund] = useState<PettyCashFund | null>(null);
  const [replAcc, setReplAcc] = useState('');
  const [replAmt, setReplAmt] = useState('');

  // New Voucher Modal
  const [voucherModal, setVoucherModal] = useState(false);
  const [vFundId, setVFundId] = useState('');
  const [vTitle, setVTitle] = useState('');
  const [vAmt, setVAmt] = useState('');
  const [vGl, setVGl] = useState('6100');
  const [vCcId, setVCcId] = useState('');
  const [vReceipt, setVReceipt] = useState('');
  const [vAutoApprove, setVAutoApprove] = useState(false);

  useEffect(() => {
    Promise.all([api.listFixedAssets(), api.listPettyCashFunds(), api.listPettyCashVouchers()])
      .then(([a, f, v]) => {
        setAssets(a);
        setFunds(f);
        setVouchers(v);
        if (f.length > 0 && !vFundId) setVFundId(f[0].id);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    if (accounts.length > 0 && !replAcc) setReplAcc(accounts[0].id);
  }, [accounts, replAcc]);

  const totalCost = assets.filter((a) => a.status !== 'disposed').reduce((s, a) => s + a.purchase_cost_irt, 0);
  const totalBook = assets.filter((a) => a.status !== 'disposed').reduce((s, a) => s + a.book_value_irt, 0);
  const totalMonthlyDepr = assets.filter((a) => a.status === 'active').reduce((s, a) => s + a.monthly_depreciation_irt, 0);
  const pendingVouchers = vouchers.filter((v) => v.status === 'pending');

  const handleRunDepreciation = async () => {
    setDeprRunning(true);
    try {
      const res = await api.runMonthlyDepreciation();
      if (res.assets_processed === 0) {
        pushToast('استهلاک ماه جاری قبلاً ثبت شده است', 'هیچ دارایی جدیدی مشمول استهلاک این ماه نبود', 'info');
      } else {
        pushToast(
          'سند استهلاک ماهانه ثبت شد',
          `${res.assets_processed} دارایی • مبلغ ${fmtMoney(res.total_depreciation_irt, 'IRT', settings)}`,
          'success'
        );
      }
      await refreshAll();
    } catch (err) {
      pushToast('خطا در استهلاک', err instanceof Error ? err.message : 'ناموفق', 'error');
    } finally {
      setDeprRunning(false);
    }
  };

  const handleCreateAsset = async (e: React.FormEvent) => {
    e.preventDefault();
    const cost = Number(toLatinDigits(aCost).replace(/,/g, '')) || 0;
    if (!aName.trim() || cost <= 0) return;
    try {
      await api.createFixedAsset({
        name: aName.trim(),
        category: aCat,
        cost_center_id: aCcId || undefined,
        purchase_cost_irt: cost,
        salvage_value_irt: Number(toLatinDigits(aSalvage).replace(/,/g, '')) || 0,
        useful_life_months: Number(toLatinDigits(aLife)) || 60,
        depreciation_method: aMethod,
        account_id: aAccId || undefined,
      });
      setAssetModal(false);
      setAName('');
      setACost('');
      pushToast('دارایی ثابت ثبت شد', 'سند دوطرفه دارایی در دفترکل درج شد', 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت اموال', err instanceof Error ? err.message : 'ناموفق', 'error');
    }
  };

  const handleCreateFund = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!fName.trim() || !fCustodian.trim()) return;
    try {
      await api.createPettyCashFund({
        name: fName.trim(),
        custodian_name: fCustodian.trim(),
        cost_center_id: fCcId || undefined,
        imprest_limit_irt: Number(toLatinDigits(fLimit).replace(/,/g, '')) || 0,
        initial_balance_irt: Number(toLatinDigits(fInit).replace(/,/g, '')) || 0,
        source_account_id: fSrcAcc || undefined,
      });
      setFundModal(false);
      setFName('');
      setFCustodian('');
      pushToast('تنخواه‌گردان جدید تعریف شد', fName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ساخت تنخواه ناموفق بود', 'error');
    }
  };

  const handleReplenish = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!replFund || !replAcc) return;
    const amt = Number(toLatinDigits(replAmt).replace(/,/g, '')) || 0;
    if (amt <= 0) return;
    try {
      await api.replenishPettyCash(replFund.id, { source_account_id: replAcc, amount_irt: amt });
      setReplFund(null);
      setReplAmt('');
      pushToast('تنخواه شارژ شد', `سند انتقال از بانک به تنخواه «${replFund.name}» ثبت شد`, 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در شارژ تنخواه', err instanceof Error ? err.message : 'ناموفق', 'error');
    }
  };

  const handleCreateVoucher = async (e: React.FormEvent) => {
    e.preventDefault();
    const amt = Number(toLatinDigits(vAmt).replace(/,/g, '')) || 0;
    if (!vFundId || !vTitle.trim() || amt <= 0) return;
    try {
      await api.createPettyCashVoucher({
        fund_id: vFundId,
        title: vTitle.trim(),
        amount_irt: amt,
        gl_code: vGl,
        cost_center_id: vCcId || undefined,
        receipt_ref: vReceipt.trim() || undefined,
        auto_approve: vAutoApprove,
      });
      setVoucherModal(false);
      setVTitle('');
      setVAmt('');
      setVReceipt('');
      pushToast(
        vAutoApprove ? 'هزینه تنخواه تایید و سند شد' : 'سند تنخواه در صف تایید ثبت شد',
        vTitle.trim(),
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت سند تنخواه', err instanceof Error ? err.message : 'ناموفق', 'error');
    }
  };

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Top Tabs */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          <button
            onClick={() => setTab('petty')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'petty' ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <Wallet className="h-3.5 w-3.5" />
            تنخواه‌گردان و کارتابل تایید
            {pendingVouchers.length > 0 && (
              <span className="tnum rounded-full bg-rose-500 px-1.5 py-0.5 text-[10px] text-white">
                {fmtDigits(pendingVouchers.length, settings.persian_digits)}
              </span>
            )}
          </button>
          <button
            onClick={() => setTab('assets')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'assets' ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <HardDrive className="h-3.5 w-3.5" />
            اموال، دارایی‌های ثابت و استهلاک ({fmtDigits(assets.length, settings.persian_digits)})
          </button>
        </div>

        <div className="flex flex-wrap gap-2">
          {tab === 'petty' ? (
            <>
              <button onClick={() => setFundModal(true)} className="btn-ghost !py-2 !text-xs">
                <Plus className="h-4 w-4 text-cyan-400" />
                تنخواه‌دار جدید
              </button>
              <button onClick={() => setVoucherModal(true)} className="btn-primary !py-2 !text-xs">
                <Plus className="h-4 w-4" />
                ثبت هزینه تنخواه
              </button>
            </>
          ) : (
            <>
              <button onClick={handleRunDepreciation} disabled={deprRunning} className="btn-ghost !py-2 !text-xs border-amber-500/40 text-amber-400">
                <TrendingDown className="h-4 w-4" />
                {deprRunning ? 'در حال ثبت...' : 'محاسبه و ثبت استهلاک ماه جاری'}
              </button>
              <button onClick={() => setAssetModal(true)} className="btn-primary !py-2 !text-xs">
                <Plus className="h-4 w-4" />
                ثبت دارایی ثابت جدید
              </button>
            </>
          )}
        </div>
      </div>

      {/* TAB 1: PETTY CASH IMPREST FUNDS & VOUCHER APPROVAL */}
      {tab === 'petty' && (
        <div className="space-y-5">
          <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
            {funds.map((f) => {
              const pct = f.imprest_limit_irt > 0 ? Math.min(100, Math.round((f.current_balance_irt / f.imprest_limit_irt) * 100)) : 100;
              return (
                <div key={f.id} className="surface-card p-5 space-y-3">
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <div className="text-sm font-black">{f.name}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">
                        تنخواه‌دار: {f.custodian_name} {f.cost_center_name ? `• ${f.cost_center_name}` : ''}
                      </div>
                    </div>
                    <button
                      onClick={() => {
                        setReplFund(f);
                        setReplAmt(String(Math.max(0, f.imprest_limit_irt - f.current_balance_irt)));
                      }}
                      className="btn-ghost !py-1.5 !text-xs text-cyan-400"
                    >
                      <RefreshCw className="h-3.5 w-3.5" />
                      شارژ تنخواه
                    </button>
                  </div>

                  <div className="flex items-end justify-between">
                    <div>
                      <div className="text-[11px] text-[var(--text-muted)]">موجودی فعلی تنخواه</div>
                      <div className="tnum text-xl font-black text-emerald-400">
                        {fmtMoney(f.current_balance_irt, 'IRT', settings)}
                      </div>
                    </div>
                    <div className="text-left text-[11px] text-[var(--text-secondary)] tnum">
                      <div>سقف: {fmtMoney(f.imprest_limit_irt, 'IRT', settings)}</div>
                      {f.pending_vouchers_count > 0 && (
                        <div className="text-amber-400 font-bold">
                          {fmtDigits(f.pending_vouchers_count, settings.persian_digits)} سند در انتظار ({fmtMoney(f.pending_vouchers_irt, 'IRT', settings)})
                        </div>
                      )}
                    </div>
                  </div>
                  <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                    <div className="h-full rounded-full bg-cyan-500" style={{ width: `${pct}%` }} />
                  </div>
                </div>
              );
            })}
          </div>

          <div className="surface-card overflow-hidden">
            <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">
              اسناد هزینه تنخواه (کارتابل بررسی و تایید مدیر مالی)
            </div>
            <div className="divide-y divide-[var(--border-subtle)]">
              {vouchers.map((v) => (
                <div key={v.id} className="flex flex-wrap items-center justify-between gap-3 px-5 py-3.5 text-xs">
                  <div className="min-w-0 space-y-0.5">
                    <div className="flex flex-wrap items-center gap-2">
                      <span className="font-mono text-[11px] text-cyan-400" dir="ltr">{v.voucher_number}</span>
                      <span className="font-bold">{v.title}</span>
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                          v.status === 'approved'
                            ? 'bg-emerald-500/15 text-emerald-400'
                            : v.status === 'rejected'
                            ? 'bg-rose-500/15 text-rose-400'
                            : 'bg-amber-500/15 text-amber-400'
                        }`}
                      >
                        {v.status === 'approved' ? 'تایید و سندشده' : v.status === 'rejected' ? 'ردشده' : 'منتظر تایید'}
                      </span>
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">
                      {v.fund_name} • تاریخ: {fmtDigits(v.jalali_date, settings.persian_digits)}
                      {v.cost_center_name ? ` • مرکز هزینه: ${v.cost_center_name}` : ''}
                      {v.receipt_ref ? ` • رسید: ${v.receipt_ref}` : ''}
                    </div>
                  </div>

                  <div className="flex items-center gap-3 shrink-0">
                    <span className="tnum text-sm font-black">{fmtMoney(v.amount_irt, 'IRT', settings)}</span>
                    {v.status === 'pending' && (
                      <div className="flex items-center gap-1.5">
                        <button
                          onClick={async () => {
                            try {
                              await api.reviewPettyCashVoucher(v.id, true);
                              pushToast('سند تنخواه تایید شد', 'از تنخواه کسر و سند هزینه دوطرفه ثبت شد', 'success');
                              await refreshAll();
                            } catch (err) {
                              pushToast('خطا در تایید', err instanceof Error ? err.message : 'ناموفق', 'error');
                            }
                          }}
                          className="flex items-center gap-1 rounded-xl bg-emerald-500 px-3 py-1.5 text-[11px] font-bold text-white hover:bg-emerald-400 cursor-pointer"
                        >
                          <Check className="h-3.5 w-3.5" />
                          تایید
                        </button>
                        <button
                          onClick={async () => {
                            try {
                              await api.reviewPettyCashVoucher(v.id, false);
                              pushToast('سند تنخواه رد شد', v.voucher_number, 'info');
                              await refreshAll();
                            } catch (err) {
                              pushToast('خطا', err instanceof Error ? err.message : 'ناموفق', 'error');
                            }
                          }}
                          className="btn-ghost !py-1.5 !text-[11px] text-rose-400"
                        >
                          <X className="h-3.5 w-3.5" />
                          رد
                        </button>
                      </div>
                    )}
                  </div>
                </div>
              ))}
              {vouchers.length === 0 && (
                <div className="py-10 text-center text-xs text-[var(--text-muted)]">هنوز سند تنخواهی ثبت نشده است.</div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: FIXED ASSETS & AUTOMATED DEPRECIATION */}
      {tab === 'assets' && (
        <div className="space-y-5">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">جمع بهای تمام‌شده اموال</div>
              <div className="tnum mt-1 text-lg font-black">{fmtMoney(totalCost, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">ارزش دفتری خالص (پس از استهلاک)</div>
              <div className="tnum mt-1 text-lg font-black text-emerald-400">{fmtMoney(totalBook, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">هزینه استهلاک ماهانه جاری</div>
              <div className="tnum mt-1 text-lg font-black text-amber-400">{fmtMoney(totalMonthlyDepr, 'IRT', settings)}</div>
            </div>
          </div>

          <div className="surface-card overflow-hidden">
            <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">
              دفتر اموال و دارایی‌های ثابت شرکت (GL 1510 / 1590)
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-right text-xs">
                <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                  <tr>
                    <th className="px-4 py-3">کد / نام دارایی</th>
                    <th className="px-4 py-3">گروه / مرکز هزینه</th>
                    <th className="px-4 py-3">بهای خرید</th>
                    <th className="px-4 py-3">استهلاک ماهانه</th>
                    <th className="px-4 py-3">استهلاک انباشته</th>
                    <th className="px-4 py-3">ارزش دفتری</th>
                    <th className="px-4 py-3">وضعیت</th>
                    <th className="px-4 py-3"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {assets.map((a) => (
                    <tr key={a.id} className="hover:bg-[var(--bg-surface-2)]/40">
                      <td className="px-4 py-3">
                        <div className="font-bold">{a.name}</div>
                        <div className="text-[11px] text-[var(--text-muted)]">
                          <span className="font-mono">{a.asset_code}</span> • خرید: {fmtDigits(a.jalali_purchase_date, settings.persian_digits)}
                        </div>
                      </td>
                      <td className="px-4 py-3 text-[var(--text-secondary)]">
                        <div>{a.category}</div>
                        <div className="text-[10px] text-[var(--text-muted)]">{a.cost_center_name || 'عمومی'}</div>
                      </td>
                      <td className="tnum px-4 py-3 font-bold">{fmtMoney(a.purchase_cost_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 text-amber-400">{fmtMoney(a.monthly_depreciation_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 text-rose-400">{fmtMoney(a.accumulated_depreciation_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 font-black text-emerald-400">{fmtMoney(a.book_value_irt, 'IRT', settings)}</td>
                      <td className="px-4 py-3">
                        <span className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                          a.status === 'active'
                            ? 'bg-emerald-500/15 text-emerald-400'
                            : a.status === 'fully_depreciated'
                            ? 'bg-indigo-500/15 text-indigo-400'
                            : 'bg-slate-500/15 text-slate-400'
                        }`}>
                          {a.status === 'active' ? 'فعال' : a.status === 'fully_depreciated' ? 'مستهلک کامل' : 'اسقاط‌شده'}
                        </span>
                      </td>
                      <td className="px-4 py-3">
                        {a.status === 'active' && (
                          <button
                            onClick={async () => {
                              if (!confirm(`دارایی «${a.name}» از رده خارج (اسقاط) شود؟`)) return;
                              await api.disposeFixedAsset(a.id);
                              pushToast('دارایی از رده خارج شد', a.name, 'info');
                              await refreshAll();
                            }}
                            className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                          >
                            <Trash2 className="h-3.5 w-3.5" />
                          </button>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* Modals */}
      {assetModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setAssetModal(false)}>
          <div className="surface-card animate-in w-full max-w-lg p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ثبت دارایی ثابت / اموال جدید شرکت</h3>
            <form onSubmit={handleCreateAsset} className="space-y-3">
              <input required value={aName} onChange={(e) => setAName(e.target.value)} placeholder="نام دارایی (مثلاً سرور دیتاسنتر، خودرو، لپ‌تاپ) *" className="input-field" />
              <div className="grid grid-cols-2 gap-2.5">
                <input value={aCat} onChange={(e) => setACat(e.target.value)} placeholder="گروه دارایی" className="input-field" />
                <select value={aCcId} onChange={(e) => setACcId(e.target.value)} className="input-field text-xs">
                  <option value="">مرکز هزینه (اختیاری)</option>
                  {costCenters.map((c) => <option key={c.id} value={c.id}>{c.code} — {c.name}</option>)}
                </select>
              </div>
              <div className="grid grid-cols-3 gap-2">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">بهای خرید (تومان) *</label>
                  <input required value={aCost} onChange={(e) => setACost(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">ارزش اسقاط</label>
                  <input value={aSalvage} onChange={(e) => setASalvage(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">عمر مفید (ماه)</label>
                  <input value={aLife} onChange={(e) => setALife(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2.5">
                <select value={aMethod} onChange={(e) => setAMethod(e.target.value as 'straight_line' | 'declining_balance')} className="input-field text-xs">
                  <option value="straight_line">روش خط مستقیم (Straight-Line)</option>
                  <option value="declining_balance">روش مانده نزولی (Declining Balance)</option>
                </select>
                <select value={aAccId} onChange={(e) => setAAccId(e.target.value)} className="input-field text-xs">
                  <option value="">ثبت اول دوره (بدون کسر از بانک)</option>
                  {accounts.map((a) => <option key={a.id} value={a.id}>خرید نقد از: {a.name}</option>)}
                </select>
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setAssetModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت دارایی و سند دوطرفه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {fundModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setFundModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">تعریف تنخواه‌گردان جدید</h3>
            <form onSubmit={handleCreateFund} className="space-y-3">
              <input required value={fName} onChange={(e) => setFName(e.target.value)} placeholder="عنوان تنخواه (مثلاً تنخواه دفتر مرکزی) *" className="input-field" />
              <input required value={fCustodian} onChange={(e) => setFCustodian(e.target.value)} placeholder="نام تنخواه‌دار *" className="input-field" />
              <select value={fCcId} onChange={(e) => setFCcId(e.target.value)} className="input-field text-xs">
                <option value="">مرکز هزینه مرتبط (اختیاری)</option>
                {costCenters.map((c) => <option key={c.id} value={c.id}>{c.code} — {c.name}</option>)}
              </select>
              <div className="grid grid-cols-2 gap-2">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">سقف تنخواه (تومان)</label>
                  <input value={fLimit} onChange={(e) => setFLimit(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">شارژ اولیه (تومان)</label>
                  <input value={fInit} onChange={(e) => setFInit(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>
              <select value={fSrcAcc} onChange={(e) => setFSrcAcc(e.target.value)} className="input-field text-xs">
                <option value="">تأمین از سرمایه اول دوره</option>
                {accounts.map((a) => <option key={a.id} value={a.id}>برداشت شارژ اولیه از: {a.name}</option>)}
              </select>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setFundModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره تنخواه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {replFund && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setReplFund(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">شارژ مجدد تنخواه «{replFund.name}»</h3>
            <form onSubmit={handleReplenish} className="space-y-3">
              <select value={replAcc} onChange={(e) => setReplAcc(e.target.value)} className="input-field text-xs">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <input required value={replAmt} onChange={(e) => setReplAmt(e.target.value)} placeholder="مبلغ شارژ (تومان)" className="input-field tnum font-bold" dir="ltr" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setReplFund(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">شارژ و ثبت سند</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {voucherModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setVoucherModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ثبت سند هزینه تنخواه</h3>
            <form onSubmit={handleCreateVoucher} className="space-y-3">
              <select required value={vFundId} onChange={(e) => setVFundId(e.target.value)} className="input-field text-xs">
                {funds.map((f) => <option key={f.id} value={f.id}>{f.name} ({f.custodian_name})</option>)}
              </select>
              <input required value={vTitle} onChange={(e) => setVTitle(e.target.value)} placeholder="شرح هزینه تنخواه *" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input required value={vAmt} onChange={(e) => setVAmt(e.target.value)} placeholder="مبلغ (تومان) *" className="input-field tnum font-bold" dir="ltr" />
                <select value={vGl} onChange={(e) => setVGl(e.target.value)} className="input-field text-xs">
                  <option value="6100">6100 — هزینه‌های عملیاتی</option>
                  <option value="6200">6200 — مالیات/کارمزد/اداری</option>
                </select>
              </div>
              <div className="grid grid-cols-2 gap-2">
                <select value={vCcId} onChange={(e) => setVCcId(e.target.value)} className="input-field text-xs">
                  <option value="">مرکز هزینه تنخواه</option>
                  {costCenters.map((c) => <option key={c.id} value={c.id}>{c.code} — {c.name}</option>)}
                </select>
                <input value={vReceipt} onChange={(e) => setVReceipt(e.target.value)} placeholder="شماره فاکتور/رسید" className="input-field" />
              </div>
              <label className="flex items-center gap-2 text-xs cursor-pointer">
                <input type="checkbox" checked={vAutoApprove} onChange={(e) => setVAutoApprove(e.target.checked)} className="accent-cyan-500" />
                تایید فوری و ثبت مستقیم سند دوطرفه در دفترکل
              </label>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setVoucherModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت سند تنخواه</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
