import React, { useEffect, useState } from 'react';
import { CalendarClock, CheckCircle2, HandCoins, Plus, Repeat, Trash2, Users, X } from 'lucide-react';
import { ChequesSection } from '../components/ChequesSection';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { LoanSavingsCalculator } from '../components/LoanSavingsCalculator';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { Debt, DebtOptimizeResult, RecurringBill } from '../lib/types';

export const DebtsBillsPage: React.FC = () => {
  const { accounts, categories, settings, isPersonalMode, setSplitModalOpen, refreshAll, refreshTrigger, pushToast } = useApp();
  const [debts, setDebts] = useState<Debt[]>([]);
  const [bills, setBills] = useState<RecurringBill[]>([]);

  const [debtModal, setDebtModal] = useState(false);
  const [dKind, setDKind] = useState<'receivable' | 'payable'>('receivable');
  const [dPerson, setDPerson] = useState('');
  const [dTitle, setDTitle] = useState('');
  const [dAmount, setDAmount] = useState('');
  const [dDue, setDDue] = useState('');

  const [payDebtTarget, setPayDebtTarget] = useState<Debt | null>(null);
  const [payAcc, setPayAcc] = useState('');
  const [payAmt, setPayAmt] = useState('');

  const [billModal, setBillModal] = useState(false);
  const [bTitle, setBTitle] = useState('');
  const [bAmt, setBAmt] = useState('');
  const [bCur, setBCur] = useState('IRT');
  const [bAcc, setBAcc] = useState('');
  const [bFreq, setBFreq] = useState('monthly');

  // v4.2.0 Avalanche vs Snowball Debt Payoff Optimizer
  const [optBudget, setOptBudget] = useState('10000000');
  const [optRes, setOptRes] = useState<DebtOptimizeResult | null>(null);
  const [optBusy, setOptBusy] = useState(false);

  const runDebtOptimizer = async () => {
    setOptBusy(true);
    try {
      const budget = Number(toLatinDigits(optBudget).replace(/,/g, '')) || 5_000_000;
      setOptRes(await api.optimizeDebts({ monthly_budget_irt: budget, default_annual_rate_pct: 23 }));
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'بدهی بازی وجود ندارد', 'error');
    } finally {
      setOptBusy(false);
    }
  };

  useEffect(() => {
    Promise.all([api.listDebts(), api.listRecurring()])
      .then(([d, r]) => {
        setDebts(d);
        setBills(r);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    if (accounts.length > 0 && !payAcc) setPayAcc(accounts[0].id);
    if (accounts.length > 0 && !bAcc) setBAcc(accounts[0].id);
  }, [accounts, payAcc, bAcc]);

  const handleCreateDebt = async (e: React.FormEvent) => {
    e.preventDefault();
    const amt = Number(toLatinDigits(dAmount).replace(/,/g, ''));
    if (!dPerson.trim() || !amt) return;
    await api.createDebt({
      kind: dKind,
      person_name: dPerson.trim(),
      title: dTitle.trim() || (dKind === 'receivable' ? 'طلب شخصی' : 'بدهی شخصی'),
      total_amount: amt,
      due_date: dDue.trim() || undefined,
    });
    setDebtModal(false);
    setDPerson('');
    setDTitle('');
    setDAmount('');
    setDDue('');
    pushToast('ثبت شد', `${dKind === 'receivable' ? 'طلب' : 'بدهی'} ${dPerson} اضافه شد`, 'success');
    await refreshAll();
  };

  const handlePayDebt = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payDebtTarget || !payAcc) return;
    const amt = Number(toLatinDigits(payAmt).replace(/,/g, '')) || payDebtTarget.remaining_amount;
    await api.payDebt(payDebtTarget.id, { account_id: payAcc, amount: amt });
    setPayDebtTarget(null);
    pushToast('تسویه ثبت شد', 'تراکنش مربوطه به‌صورت خودکار در حساب اعمال شد', 'success');
    await refreshAll();
  };

  const handleCreateBill = async (e: React.FormEvent) => {
    e.preventDefault();
    const amt = Number(toLatinDigits(bAmt).replace(/,/g, ''));
    if (!bTitle.trim() || !amt) return;
    const toolCat = categories.find((c) => c.id === 'cat_exp_tools')?.id;
    await api.createRecurring({
      title: bTitle.trim(),
      amount: amt,
      currency: bCur,
      account_id: bAcc || undefined,
      category_id: toolCat,
      frequency: bFreq,
    });
    setBillModal(false);
    setBTitle('');
    setBAmt('');
    pushToast('اشتراک / هزینه دوره‌ای اضافه شد', bTitle, 'success');
    await refreshAll();
  };

  return (
    <div className="animate-in space-y-6 pb-8">
      <div className="grid grid-cols-1 gap-6 xl:grid-cols-12">
      {/* Left: Debts & Receivables */}
      <div className="space-y-4 xl:col-span-7">
        <div className="surface-card flex items-center justify-between p-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
              <HandCoins className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">بدهی‌ها و طلب‌ها</h2>
              <p className="text-[11px] text-[var(--text-muted)]">ثبت تسویه جزئی یا کامل با اتصال مستقیم به موجودی حساب‌ها</p>
            </div>
          </div>
          <div className="flex items-center gap-2">
            {isPersonalMode && (
              <button
                onClick={() => setSplitModalOpen(true)}
                className="btn-ghost !py-2 !text-xs border-emerald-500/35 text-emerald-400"
              >
                <Users className="h-3.5 w-3.5" />
                تقسیم دُنگ
              </button>
            )}
            <button onClick={() => setDebtModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              مورد جدید
            </button>
          </div>
        </div>

        <div className="space-y-3">
          {debts.map((d) => {
            const pct = d.total_amount > 0 ? Math.round((d.paid_amount / d.total_amount) * 100) : 0;
            const isRec = d.kind === 'receivable';
            return (
              <div key={d.id} className="surface-card surface-card-hover p-4 space-y-3">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <span
                        className={`rounded-md px-2 py-0.5 text-[10px] font-bold ${
                          isRec ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                        }`}
                      >
                        {isRec ? 'طلب از دیگران' : 'بدهی / قسط'}
                      </span>
                      <span className="text-sm font-bold">{d.person_name}</span>
                    </div>
                    <div className="mt-1 text-xs text-[var(--text-secondary)]">{d.title}</div>
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    {d.status !== 'settled' ? (
                      <button
                        onClick={() => {
                          setPayDebtTarget(d);
                          setPayAmt(String(d.remaining_amount));
                        }}
                        className="btn-ghost !py-1.5 !px-3 !text-[11px] text-emerald-400"
                      >
                        <CheckCircle2 className="h-3.5 w-3.5" />
                        ثبت تسویه
                      </button>
                    ) : (
                      <span className="rounded-full bg-emerald-500/15 px-2.5 py-1 text-[11px] font-bold text-emerald-400">
                        تسویه کامل
                      </span>
                    )}
                    <button
                      type="button"
                      title="حذف بدهی/طلب"
                      onClick={async () => {
                        if (!confirm(`مورد «${d.person_name} — ${d.title}» حذف شود؟`)) return;
                        await api.deleteDebt(d.id);
                        pushToast('حذف شد', d.person_name, 'info');
                        await refreshAll();
                      }}
                      className="p-1.5 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                  <div
                    className={`h-full rounded-full ${isRec ? 'bg-emerald-400' : 'bg-amber-400'}`}
                    style={{ width: `${pct}%` }}
                  />
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
                  <span className="tnum text-[var(--text-secondary)]">
                    مانده: <b className="text-[var(--text-primary)]">{fmtMoney(d.remaining_amount, d.currency, settings)}</b>{' '}
                    از {fmtMoney(d.total_amount, d.currency, settings)}
                  </span>
                  {d.jalali_due_date && (
                    <span className="tnum text-[11px] text-[var(--text-muted)]">
                      سررسید: {fmtDigits(d.jalali_due_date, settings.persian_digits)}
                    </span>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Right: Recurring Subscriptions & Bills */}
      <div className="space-y-4 xl:col-span-5">
        <div className="surface-card flex items-center justify-between p-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-400">
              <Repeat className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">اشتراک‌ها و هزینه‌های دوره‌ای</h2>
              <p className="text-[11px] text-[var(--text-muted)]">اجاره، سرور، اینترنت، اقساط ماهانه</p>
            </div>
          </div>
          <button onClick={() => setBillModal(true)} className="btn-ghost !py-2 !text-xs">
            <Plus className="h-4 w-4 text-indigo-400" />
            افزودن
          </button>
        </div>

        <div className="space-y-3">
          {bills.map((b) => (
            <div key={b.id} className="surface-card surface-card-hover p-4 flex items-center justify-between gap-3">
              <div className="min-w-0">
                <div className="truncate text-sm font-bold">{b.title}</div>
                <div className="mt-1 flex items-center gap-2 text-[11px] text-[var(--text-muted)]">
                  <CalendarClock className="h-3.5 w-3.5 text-indigo-400" />
                  <span className="tnum">سررسید بعدی: {fmtDigits(b.jalali_next_due_date, settings.persian_digits)}</span>
                  {b.account_name && <span>• {b.account_name}</span>}
                </div>
              </div>
              <div className="flex flex-col items-end gap-2 shrink-0">
                <span className="tnum text-xs font-extrabold">{fmtMoney(b.amount, b.currency, settings)}</span>
                <div className="flex items-center gap-1.5">
                  <button
                    onClick={async () => {
                      await api.payRecurring(b.id);
                      pushToast('پرداخت دوره‌ای ثبت شد', `${b.title} کسر شد و سررسید به دوره بعد رفت`, 'success');
                      await refreshAll();
                    }}
                    className="rounded-lg bg-indigo-500/15 px-2.5 py-1 text-[11px] font-semibold text-indigo-400 hover:bg-indigo-500/25 cursor-pointer"
                  >
                    پرداخت این دوره
                  </button>
                  <button
                    type="button"
                    title="حذف اشتراک / قسط"
                    onClick={async () => {
                      if (!confirm(`هزینه دوره‌ای «${b.title}» حذف شود؟`)) return;
                      await api.deleteRecurring(b.id);
                      pushToast('حذف شد', b.title, 'info');
                      await refreshAll();
                    }}
                    className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            </div>
          ))}
        </div>
      </div>
      </div>

      {/* Iranian Sayad Cheques Manager */}
      {/* Cheques + Calculator + Debt Optimizer */}
      {debts.some((d) => d.kind === 'payable' && d.status !== 'settled') && (
        <div className="surface-card p-5 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-sm font-black">بهینه‌ساز الگوریتمی تسویه بدهی‌ها (Avalanche در برابر Snowball)</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                شبیه‌سازی ماه‌به‌ماه بهمن (کمترین بهره کل) در مقایسه با گلوله برفی (سریع‌ترین بستن بدهی‌های کوچک)
              </p>
            </div>
            <div className="flex items-center gap-2">
              <input
                value={optBudget}
                onChange={(e) => setOptBudget(e.target.value)}
                placeholder="بودجه ماهانه (تومان)"
                className="input-field tnum !w-36 !py-1.5 !text-xs font-bold"
                dir="ltr"
              />
              <button type="button" disabled={optBusy} onClick={runDebtOptimizer} className="btn-primary !py-1.5 !text-xs">
                {optBusy ? 'در حال محاسبه...' : 'محاسبه مسیر بهینه'}
              </button>
            </div>
          </div>
          {optRes && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3 text-xs">
              <div className="surface-inset p-3">
                <div className="text-[10px] text-[var(--text-muted)]">استراتژی بهمن (Avalanche)</div>
                <div className="tnum mt-1 font-black text-emerald-400">
                  {fmtDigits(optRes.avalanche.total_months, settings.persian_digits)} ماه • سود:{' '}
                  {fmtMoney(optRes.avalanche.total_interest_paid_irt, 'IRT', settings)}
                </div>
              </div>
              <div className="surface-inset p-3">
                <div className="text-[10px] text-[var(--text-muted)]">استراتژی گلوله برفی (Snowball)</div>
                <div className="tnum mt-1 font-black text-amber-400">
                  {fmtDigits(optRes.snowball.total_months, settings.persian_digits)} ماه • سود:{' '}
                  {fmtMoney(optRes.snowball.total_interest_paid_irt, 'IRT', settings)}
                </div>
              </div>
              <div className="surface-inset p-3">
                <div className="text-[10px] text-[var(--text-muted)]">پیشنهاد الگوریتم</div>
                <div className="mt-1 text-[11px] font-bold text-indigo-300">{optRes.advice_fa}</div>
              </div>
            </div>
          )}
        </div>
      )}
      <ChequesSection />

      {/* Everyday Iranian Loan Installment & Savings Goal Calculator */}
      <LoanSavingsCalculator />

      {/* Modals */}
      {debtModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setDebtModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">ثبت بدهی یا طلب جدید</h3><button onClick={() => setDebtModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={handleCreateDebt} className="space-y-3">
              <div className="grid grid-cols-2 gap-2">
                <button type="button" onClick={() => setDKind('receivable')} className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${dKind === 'receivable' ? 'bg-emerald-500 text-white' : 'bg-[var(--bg-surface-2)]'}`}>طلب از دیگران</button>
                <button type="button" onClick={() => setDKind('payable')} className={`rounded-xl py-2 text-xs font-bold cursor-pointer ${dKind === 'payable' ? 'bg-rose-500 text-white' : 'bg-[var(--bg-surface-2)]'}`}>بدهی / قسط من</button>
              </div>
              <input required value={dPerson} onChange={(e) => setDPerson(e.target.value)} placeholder="نام شخص یا بانک *" className="input-field" />
              <input value={dTitle} onChange={(e) => setDTitle(e.target.value)} placeholder="بابت چه موضوعی؟" className="input-field" />
              <input required value={dAmount} onChange={(e) => setDAmount(e.target.value)} placeholder="مبلغ کل (تومان)" className="input-field tnum" dir="ltr" />
              <JalaliDatePicker value={dDue} onChange={setDDue} persianDigits={settings.persian_digits} placeholder="سررسید شمسی (اختیاری)" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setDebtModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {payDebtTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setPayDebtTarget(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-bold">ثبت تسویه {payDebtTarget.person_name}</h3>
            <form onSubmit={handlePayDebt} className="space-y-3">
              <select value={payAcc} onChange={(e) => setPayAcc(e.target.value)} className="input-field">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name} ({a.currency})</option>)}
              </select>
              <input required value={payAmt} onChange={(e) => setPayAmt(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setPayDebtTarget(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">تایید تسویه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {billModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setBillModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">افزودن اشتراک یا هزینه دوره‌ای</h3><button onClick={() => setBillModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={handleCreateBill} className="space-y-3">
              <input required value={bTitle} onChange={(e) => setBTitle(e.target.value)} placeholder="عنوان (مثلاً اشتراک اینترنت یا سرور)" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input required value={bAmt} onChange={(e) => setBAmt(e.target.value)} placeholder="مبلغ" className="input-field tnum" dir="ltr" />
                <select value={bCur} onChange={(e) => setBCur(e.target.value)} className="input-field">
                  <option value="IRT">تومان</option>
                  <option value="USDT">تتر</option>
                  <option value="USD">دلار</option>
                </select>
              </div>
              <select value={bAcc} onChange={(e) => setBAcc(e.target.value)} className="input-field">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <select value={bFreq} onChange={(e) => setBFreq(e.target.value)} className="input-field">
                <option value="monthly">ماهانه</option>
                <option value="weekly">هفتگی</option>
                <option value="yearly">سالانه</option>
              </select>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setBillModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
