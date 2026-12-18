import React, { useState } from 'react';
import { AlertTriangle, Calculator, Check, CheckCircle2, FileCheck2, Plus, Trash2, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { RasGiriResult } from '../lib/types';
import { JalaliDatePicker } from './JalaliDatePicker';

export const ChequesSection: React.FC = () => {
  const { cheques, accounts, settings, refreshAll, pushToast } = useApp();
  const [modalOpen, setModalOpen] = useState(false);
  const [kind, setKind] = useState<'payable' | 'receivable'>('payable');
  const [partyName, setPartyName] = useState('');
  const [bankName, setBankName] = useState('');
  const [sayadId, setSayadId] = useState('');
  const [amount, setAmount] = useState('');
  const [dueDate, setDueDate] = useState('');
  const [accountId, setAccountId] = useState('');
  const [notes, setNotes] = useState('');
  const [busyId, setBusyId] = useState<string | null>(null);

  // v4.0 Sayad Check Ras-Giri state
  const [rasOpen, setRasOpen] = useState(false);
  const [rasSelected, setRasSelected] = useState<Record<string, boolean>>({});
  const [rasRate, setRasRate] = useState('3');
  const [rasRes, setRasRes] = useState<RasGiriResult | null>(null);
  const [rasLoading, setRasLoading] = useState(false);

  const pendingCheques = cheques.filter((c) => c.status === 'pending');

  const handleComputeRasGiri = async () => {
    const picked = pendingCheques.filter((c) => rasSelected[c.id] ?? true).map((c) => c.id);
    if (picked.length === 0) {
      pushToast('انتخاب چک', 'حداقل یک چک در انتظار پاس را انتخاب کنید', 'error');
      return;
    }
    setRasLoading(true);
    try {
      const rate = Number(toLatinDigits(rasRate).replace(/,/g, '')) || 0;
      const res = await api.calculateCheckRasGiri({
        cheque_ids: picked,
        monthly_discount_rate_pct: rate,
      });
      setRasRes(res);
    } catch (err) {
      pushToast('خطا در رأس‌گیری', err instanceof Error ? err.message : 'ناموفق بود', 'error');
    } finally {
      setRasLoading(false);
    }
  };

  const pendingPayable = cheques
    .filter((c) => c.status === 'pending' && c.kind === 'payable')
    .reduce((s, c) => s + c.amount, 0);
  const pendingReceivable = cheques
    .filter((c) => c.status === 'pending' && c.kind === 'receivable')
    .reduce((s, c) => s + c.amount, 0);

  const handleCreate = async (e: React.FormEvent) => {
    e.preventDefault();
    const num = Number(toLatinDigits(amount).replace(/,/g, ''));
    if (!partyName.trim() || !num || num <= 0) return;
    await api.createCheque({
      kind,
      party_name: partyName.trim(),
      bank_name: bankName.trim() || 'بانک',
      sayad_id: sayadId.trim() || undefined,
      amount: num,
      currency: 'IRT',
      due_date: dueDate.trim() || new Date().toISOString().slice(0, 10),
      account_id: accountId || accounts[0]?.id || undefined,
      notes: notes.trim() || undefined,
    });
    setModalOpen(false);
    setPartyName('');
    setBankName('');
    setSayadId('');
    setAmount('');
    setDueDate('');
    setNotes('');
    pushToast('چک صیادی ثبت شد', `${partyName} • ${fmtMoney(num, 'IRT', settings)}`, 'success');
    await refreshAll();
  };

  const handleClear = async (id: string, party: string) => {
    setBusyId(id);
    try {
      await api.clearCheque(id);
      pushToast('چک پاس شد', `تراکنش چک «${party}» به‌صورت خودکار در حساب بانکی ثبت شد`, 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setBusyId(null);
    }
  };

  return (
    <div className="surface-card p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-sky-500/15 text-sky-400">
            <FileCheck2 className="h-4.5 w-4.5" />
          </div>
          <div>
            <h2 className="text-sm font-bold">مدیریت چک‌های صیادی (پرداختی و دریافتی)</h2>
            <p className="tnum text-[11px] text-[var(--text-muted)]">
              چک پرداختی باز: <b className="text-rose-400">{fmtMoney(pendingPayable, 'IRT', settings)}</b> • چک دریافتی باز:{' '}
              <b className="text-emerald-400">{fmtMoney(pendingReceivable, 'IRT', settings)}</b>
            </p>
          </div>
        </div>
        <div className="flex flex-wrap items-center gap-2">
          {pendingCheques.length > 0 && (
            <button
              type="button"
              onClick={() => setRasOpen((v) => !v)}
              className="btn-ghost !py-2 !text-xs"
            >
              <Calculator className="h-4 w-4" style={{ color: 'var(--accent-hover)' }} />
              رأس‌گیری چک‌ها
            </button>
          )}
          <button
            onClick={() => {
              setAccountId(accounts[0]?.id ?? '');
              setModalOpen(true);
            }}
            className="btn-primary !py-2 !text-xs"
          >
            <Plus className="h-4 w-4" />
            ثبت چک صیادی
          </button>
        </div>
      </div>

      {rasOpen && pendingCheques.length > 0 && (
        <div className="surface-inset p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <div className="text-xs font-black">ماشین‌حساب رسمی رأس‌گیری چک‌های صیادی (میانگین وزنی سررسید)</div>
              <div className="text-[11px] text-[var(--text-muted)]">چک‌های مورد نظر را انتخاب و نرخ تنزیل ماهانه (اختیاری) را وارد کنید.</div>
            </div>
            <div className="flex items-center gap-2">
              <input
                value={rasRate}
                onChange={(e) => setRasRate(e.target.value)}
                className="input-field !w-28 !py-1.5 !text-xs tnum"
                dir="ltr"
                placeholder="تنزیل ماهانه %"
                title="نرخ تنزیل ماهانه (%)"
              />
              <button
                type="button"
                disabled={rasLoading}
                onClick={handleComputeRasGiri}
                className="btn-primary !py-1.5 !text-xs"
              >
                {rasLoading ? 'محاسبه...' : 'محاسبه تاریخ رأس'}
              </button>
            </div>
          </div>

          <div className="flex flex-wrap gap-2">
            {pendingCheques.map((c) => {
              const checked = rasSelected[c.id] ?? true;
              return (
                <label
                  key={c.id}
                  className={`flex items-center gap-1.5 rounded-lg border px-2.5 py-1 text-[11px] cursor-pointer ${
                    checked ? 'edition-pill font-semibold' : 'border-[var(--border-subtle)] text-[var(--text-muted)]'
                  }`}
                >
                  <input
                    type="checkbox"
                    checked={checked}
                    onChange={(e) => setRasSelected((p) => ({ ...p, [c.id]: e.target.checked }))}
                  />
                  <span>{c.party_name}</span>
                  <span className="tnum opacity-80">({fmtMoney(c.amount, 'IRT', settings)})</span>
                </label>
              );
            })}
          </div>

          {rasRes && (
            <div className="grid grid-cols-2 gap-3 rounded-xl border border-[var(--border-strong)] bg-[var(--bg-surface)] p-3 text-xs sm:grid-cols-4">
              <div>
                <div className="text-[10px] text-[var(--text-muted)]">تاریخ رأس چک‌ها</div>
                <div className="tnum mt-0.5 text-sm font-black text-emerald-500">
                  {fmtDigits(rasRes.ras_jalali_date, settings.persian_digits)}
                </div>
              </div>
              <div>
                <div className="text-[10px] text-[var(--text-muted)]">میانگین وزنی فاصله</div>
                <div className="tnum mt-0.5 font-bold">
                  {fmtDigits(rasRes.weighted_average_days, settings.persian_digits)} روز از مبنا
                </div>
              </div>
              <div>
                <div className="text-[10px] text-[var(--text-muted)]">جمع اسمی ({fmtDigits(rasRes.count, settings.persian_digits)} چک)</div>
                <div className="tnum mt-0.5 font-bold">{fmtMoney(rasRes.total_amount_irt, 'IRT', settings)}</div>
              </div>
              <div>
                <div className="text-[10px] text-[var(--text-muted)]">ارزش فعلی پس از تنزیل</div>
                <div className="tnum mt-0.5 font-bold text-amber-500">
                  {fmtMoney(rasRes.total_present_value_irt, 'IRT', settings)}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {cheques.length === 0 ? (
        <div className="surface-inset py-7 text-center text-xs text-[var(--text-muted)]">
          هیچ چک صیادی ثبت نشده است. با دکمه بالا چک‌های پرداختی یا دریافتی خود را ثبت کنید تا قبل از سررسید یادآوری شود.
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {cheques.map((c) => {
            const isRec = c.kind === 'receivable';
            const isSoon = c.status === 'pending' && c.days_until_due <= 7;
            return (
              <div
                key={c.id}
                className={`surface-inset p-4 space-y-2.5 border ${
                  isSoon ? 'border-amber-500/45' : 'border-[var(--border-subtle)]'
                }`}
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span
                        className={`rounded-md px-2 py-0.5 text-[10px] font-bold ${
                          isRec ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                        }`}
                      >
                        {isRec ? 'چک دریافتی' : 'چک پرداختی'}
                      </span>
                      <span className="truncate text-xs font-bold">{c.party_name}</span>
                      {isSoon && (
                        <span className="inline-flex items-center gap-1 rounded-full bg-amber-500/15 px-2 py-0.5 text-[10px] font-bold text-amber-400">
                          <AlertTriangle className="h-3 w-3" />
                          {c.days_until_due <= 0
                            ? 'سررسید امروز/گذشته!'
                            : `${fmtDigits(c.days_until_due, settings.persian_digits)} روز مانده`}
                        </span>
                      )}
                    </div>
                    <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-muted)]">
                      <span>{c.bank_name || 'بانک'}</span>
                      <span>•</span>
                      <span className="tnum">سررسید: {fmtDigits(c.jalali_due_date, settings.persian_digits)}</span>
                      {c.sayad_id && (
                        <>
                          <span>•</span>
                          <span className="tnum font-mono text-[10px]" dir="ltr">
                            صیاد: {c.sayad_id}
                          </span>
                        </>
                      )}
                    </div>
                  </div>

                  <span className="tnum shrink-0 text-sm font-black">
                    {fmtMoney(c.amount, c.currency, settings)}
                  </span>
                </div>

                {c.notes && <div className="text-[11px] text-[var(--text-secondary)]">{c.notes}</div>}

                <div className="flex items-center justify-between border-t border-[var(--border-subtle)] pt-2.5">
                  <div>
                    {c.status === 'cleared' ? (
                      <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[10px] font-bold text-emerald-400">
                        <CheckCircle2 className="h-3 w-3" />
                        پاس شده
                      </span>
                    ) : c.status === 'bounced' ? (
                      <span className="rounded-full bg-rose-500/15 px-2.5 py-0.5 text-[10px] font-bold text-rose-400">
                        برگشت‌خورده
                      </span>
                    ) : c.status === 'canceled' ? (
                      <span className="rounded-full bg-slate-500/15 px-2.5 py-0.5 text-[10px] font-bold text-[var(--text-muted)]">
                        باطل‌شده
                      </span>
                    ) : (
                      <span className="text-[11px] text-[var(--text-muted)]">
                        حساب: {c.account_name ?? 'پیش‌فرض'}
                      </span>
                    )}
                  </div>

                  <div className="flex items-center gap-1.5">
                    {c.status === 'pending' && (
                      <>
                        <button
                          disabled={busyId === c.id}
                          onClick={() => handleClear(c.id, c.party_name)}
                          className="flex items-center gap-1 rounded-lg bg-emerald-500/15 px-2.5 py-1 text-[11px] font-bold text-emerald-400 hover:bg-emerald-500 hover:text-white transition cursor-pointer disabled:opacity-50"
                        >
                          <Check className="h-3 w-3" />
                          پاس شد
                        </button>
                        <button
                          type="button"
                          onClick={async () => {
                            if (!confirm(`وضعیت چک «${c.party_name}» به برگشت‌خورده تغییر یابد؟`)) return;
                            await api.updateChequeStatus(c.id, 'bounced');
                            pushToast('وضعیت چک بروز شد', 'برگشت‌خورده ثبت شد', 'info');
                            await refreshAll();
                          }}
                          className="rounded-lg bg-rose-500/10 px-2 py-1 text-[10px] font-bold text-rose-400 hover:bg-rose-500/20 cursor-pointer"
                          title="ثبت برگشت چک"
                        >
                          برگشت
                        </button>
                        <button
                          type="button"
                          onClick={async () => {
                            if (!confirm(`چک «${c.party_name}» ابطال شود؟`)) return;
                            await api.updateChequeStatus(c.id, 'canceled');
                            pushToast('چک باطل شد', c.party_name, 'info');
                            await refreshAll();
                          }}
                          className="rounded-lg bg-[var(--bg-surface-2)] px-2 py-1 text-[10px] font-semibold text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
                          title="ابطال چک"
                        >
                          ابطال
                        </button>
                      </>
                    )}
                    <button
                      onClick={async () => {
                        if (!confirm(`چک «${c.party_name}» حذف شود؟`)) return;
                        await api.deleteCheque(c.id);
                        await refreshAll();
                      }}
                      className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                      title="حذف چک"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {modalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
          onClick={() => setModalOpen(false)}
        >
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold">ثبت چک صیادی جدید</h3>
              <button onClick={() => setModalOpen(false)} className="cursor-pointer">
                <X className="h-4 w-4" />
              </button>
            </div>
            <form onSubmit={handleCreate} className="space-y-3">
              <div className="grid grid-cols-2 gap-2">
                <button
                  type="button"
                  onClick={() => setKind('payable')}
                  className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${
                    kind === 'payable' ? 'bg-rose-500 text-white' : 'bg-[var(--bg-surface-2)]'
                  }`}
                >
                  چک پرداختی (من دادم)
                </button>
                <button
                  type="button"
                  onClick={() => setKind('receivable')}
                  className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${
                    kind === 'receivable' ? 'bg-emerald-500 text-white' : 'bg-[var(--bg-surface-2)]'
                  }`}
                >
                  چک دریافتی (طلب من)
                </button>
              </div>
              <input
                required
                value={partyName}
                onChange={(e) => setPartyName(e.target.value)}
                placeholder="نام طرف حساب / فروشگاه / شرکت *"
                className="input-field"
              />
              <div className="grid grid-cols-2 gap-2">
                <input
                  required
                  value={amount}
                  onChange={(e) => setAmount(e.target.value)}
                  placeholder="مبلغ (تومان) *"
                  className="input-field tnum font-bold"
                  dir="ltr"
                />
                <input
                  value={bankName}
                  onChange={(e) => setBankName(e.target.value)}
                  placeholder="نام بانک (مثلاً ملی)"
                  className="input-field"
                />
              </div>
              <input
                value={sayadId}
                onChange={(e) => setSayadId(e.target.value)}
                placeholder="شناسه ۱۶ رقمی صیاد (اختیاری)"
                className="input-field tnum font-mono text-xs"
                dir="ltr"
              />
              <JalaliDatePicker
                value={dueDate}
                onChange={setDueDate}
                persianDigits={settings.persian_digits}
                placeholder="تاریخ سررسید شمسی *"
              />
              <select value={accountId} onChange={(e) => setAccountId(e.target.value)} className="input-field">
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    حساب مرتبط: {a.name}
                  </option>
                ))}
              </select>
              <input
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                placeholder="بابت / توضیحات (اختیاری)"
                className="input-field"
              />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setModalOpen(false)} className="btn-ghost">
                  انصراف
                </button>
                <button type="submit" className="btn-primary">
                  ثبت چک
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
