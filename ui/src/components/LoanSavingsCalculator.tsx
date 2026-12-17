import React, { useMemo, useState } from 'react';
import { Calculator, Landmark, PiggyBank, Plus } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';

export const LoanSavingsCalculator: React.FC = () => {
  const { accounts, settings, refreshAll, pushToast } = useApp();
  const [tab, setTab] = useState<'loan' | 'savings'>('loan');

  // Loan calculator state
  const [principalStr, setPrincipalStr] = useState('50000000');
  const [rateStr, setRateStr] = useState('23');
  const [monthsStr, setMonthsStr] = useState('24');
  const [savingAction, setSavingAction] = useState(false);

  // Savings goal calculator state
  const [targetStr, setTargetStr] = useState('60000000');
  const [currentStr, setCurrentStr] = useState('15000000');
  const [monthlySaveStr, setMonthlySaveStr] = useState('5000000');
  const [goalTitle, setGoalTitle] = useState('');

  const loanCalc = useMemo(() => {
    const p = Math.max(0, Number(toLatinDigits(principalStr).replace(/,/g, '')) || 0);
    const annualRate = Math.max(0, Number(toLatinDigits(rateStr)) || 0);
    const n = Math.max(1, Math.min(360, Math.round(Number(toLatinDigits(monthsStr)) || 12)));
    const r = annualRate / 100 / 12;

    let monthlyPayment = 0;
    if (r === 0) {
      monthlyPayment = p / n;
    } else {
      const factor = Math.pow(1 + r, n);
      monthlyPayment = (p * r * factor) / (factor - 1);
    }
    const totalRepayment = monthlyPayment * n;
    const totalInterest = Math.max(0, totalRepayment - p);

    return {
      principal: Math.round(p),
      months: n,
      monthlyPayment: Math.round(monthlyPayment),
      totalRepayment: Math.round(totalRepayment),
      totalInterest: Math.round(totalInterest),
    };
  }, [principalStr, rateStr, monthsStr]);

  const savingsCalc = useMemo(() => {
    const target = Math.max(0, Number(toLatinDigits(targetStr).replace(/,/g, '')) || 0);
    const current = Math.max(0, Number(toLatinDigits(currentStr).replace(/,/g, '')) || 0);
    const monthly = Math.max(0, Number(toLatinDigits(monthlySaveStr).replace(/,/g, '')) || 0);
    const remaining = Math.max(0, target - current);
    const monthsNeeded = monthly > 0 ? Math.ceil(remaining / monthly) : 0;
    const pct = target > 0 ? Math.min(100, Math.round((current / target) * 100)) : 0;
    const weeklyNeeded = monthly > 0 ? Math.round(monthly / 4.33) : 0;

    return { target, current, monthly, remaining, monthsNeeded, pct, weeklyNeeded };
  }, [targetStr, currentStr, monthlySaveStr]);

  const addLoanToLedger = async () => {
    if (loanCalc.principal <= 0 || loanCalc.monthlyPayment <= 0) return;
    setSavingAction(true);
    try {
      const defAcc = accounts.find((a) => a.is_default) ?? accounts[0];
      await api.createRecurring({
        title: `قسط وام ${fmtMoney(loanCalc.principal, 'IRT', settings)}`,
        amount: loanCalc.monthlyPayment,
        currency: 'IRT',
        account_id: defAcc?.id,
        category_id: 'cat_exp_installment',
        frequency: 'monthly',
        notes: `${loanCalc.months} ماهه • سود ${rateStr}٪`,
      });
      pushToast(
        'قسط وام به لیست ماهانه اضافه شد',
        `قسط ماهانه: ${fmtMoney(loanCalc.monthlyPayment, 'IRT', settings)}`,
        'success'
      );
      await refreshAll();
    } finally {
      setSavingAction(false);
    }
  };

  const addSavingsGoal = async () => {
    if (savingsCalc.target <= 0) return;
    setSavingAction(true);
    try {
      const title = goalTitle.trim() || 'هدف پس‌انداز جدید';
      await api.createGoal({
        title,
        target_amount: savingsCalc.target,
        current_amount: savingsCalc.current,
        currency: 'IRT',
        color: '#10B981',
        notes:
          savingsCalc.monthly > 0
            ? `برنامه پس‌انداز ماهانه ${fmtMoney(savingsCalc.monthly, 'IRT', settings)} (${savingsCalc.monthsNeeded} ماه)`
            : undefined,
      });
      setGoalTitle('');
      pushToast('هدف پس‌انداز ساخته شد', title, 'success');
      await refreshAll();
    } finally {
      setSavingAction(false);
    }
  };

  return (
    <div className="surface-card p-5 space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400">
            <Calculator className="h-4.5 w-4.5" />
          </div>
          <div>
            <h2 className="text-sm font-bold">ماشین‌حساب کاربردی وام و پس‌انداز</h2>
            <p className="text-[11px] text-[var(--text-muted)]">
              محاسبه دقیق قسط ماهانه وام بانکی و برنامه‌ریزی رسیدن به اهداف مالی
            </p>
          </div>
        </div>

        <div className="flex items-center gap-1 rounded-xl bg-[var(--bg-surface-2)] p-1">
          <button
            onClick={() => setTab('loan')}
            className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
              tab === 'loan' ? 'bg-indigo-500 text-white' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            }`}
          >
            <Landmark className="h-3.5 w-3.5" />
            قسط وام بانکی
          </button>
          <button
            onClick={() => setTab('savings')}
            className={`flex items-center gap-1.5 rounded-lg px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
              tab === 'savings' ? 'bg-emerald-500 text-white' : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
            }`}
          >
            <PiggyBank className="h-3.5 w-3.5" />
            هدف پس‌انداز
          </button>
        </div>
      </div>

      {tab === 'loan' ? (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="space-y-3 lg:col-span-7">
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">مبلغ وام (تومان)</label>
              <input
                value={principalStr}
                onChange={(e) => setPrincipalStr(e.target.value)}
                className="input-field tnum font-bold"
                dir="ltr"
              />
              <div className="mt-1.5 flex flex-wrap gap-1.5">
                {[20_000_000, 50_000_000, 100_000_000, 300_000_000].map((v) => (
                  <button
                    key={v}
                    type="button"
                    onClick={() => setPrincipalStr(String(v))}
                    className="tnum rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:border-indigo-500/40 cursor-pointer"
                  >
                    {fmtDigits(v / 1_000_000, settings.persian_digits)} میلیون
                  </button>
                ))}
              </div>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">نرخ سود سالانه (درصد)</label>
                <input
                  value={rateStr}
                  onChange={(e) => setRateStr(e.target.value)}
                  className="input-field tnum font-bold"
                  dir="ltr"
                />
                <div className="mt-1.5 flex flex-wrap gap-1.5">
                  {[
                    { v: '4', l: '۴٪ قرض‌الحسنه' },
                    { v: '18', l: '۱۸٪' },
                    { v: '23', l: '۲۳٪ بانکی' },
                  ].map((r) => (
                    <button
                      key={r.v}
                      type="button"
                      onClick={() => setRateStr(r.v)}
                      className="rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2 py-0.5 text-[10px] text-[var(--text-secondary)] hover:border-indigo-500/40 cursor-pointer"
                    >
                      {r.l}
                    </button>
                  ))}
                </div>
              </div>

              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">مدت بازپرداخت (ماه)</label>
                <input
                  value={monthsStr}
                  onChange={(e) => setMonthsStr(e.target.value)}
                  className="input-field tnum font-bold"
                  dir="ltr"
                />
                <div className="mt-1.5 flex flex-wrap gap-1.5">
                  {[12, 24, 36, 48, 60].map((m) => (
                    <button
                      key={m}
                      type="button"
                      onClick={() => setMonthsStr(String(m))}
                      className="tnum rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2 py-0.5 text-[10px] text-[var(--text-secondary)] hover:border-indigo-500/40 cursor-pointer"
                    >
                      {fmtDigits(m, settings.persian_digits)} ماه
                    </button>
                  ))}
                </div>
              </div>
            </div>
          </div>

          <div className="surface-inset flex flex-col justify-between p-4 lg:col-span-5">
            <div className="space-y-3">
              <div>
                <div className="text-[11px] text-[var(--text-muted)]">مبلغ هر قسط ماهانه</div>
                <div className="tnum mt-1 text-2xl font-black text-indigo-400">
                  {fmtMoney(loanCalc.monthlyPayment, 'IRT', settings)}
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2.5 border-t border-[var(--border-subtle)] pt-3 text-xs">
                <div>
                  <div className="text-[11px] text-[var(--text-muted)]">مجموع سود بانکی</div>
                  <div className="tnum mt-0.5 font-bold text-amber-400">
                    {fmtMoney(loanCalc.totalInterest, 'IRT', settings)}
                  </div>
                </div>
                <div>
                  <div className="text-[11px] text-[var(--text-muted)]">کل مبلغ بازپرداخت</div>
                  <div className="tnum mt-0.5 font-bold">
                    {fmtMoney(loanCalc.totalRepayment, 'IRT', settings)}
                  </div>
                </div>
              </div>
            </div>

            <button
              type="button"
              disabled={savingAction || loanCalc.monthlyPayment <= 0}
              onClick={addLoanToLedger}
              className="btn-primary mt-4 w-full justify-center !py-2 !text-xs"
            >
              <Plus className="h-3.5 w-3.5" />
              افزودن این قسط به لیست اقساط ماهانه
            </button>
          </div>
        </div>
      ) : (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:col-span-7">
            <div className="sm:col-span-2">
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">عنوان هدف (اختیاری)</label>
              <input
                value={goalTitle}
                onChange={(e) => setGoalTitle(e.target.value)}
                placeholder="مثلاً خرید لپ‌تاپ، سفر شمال، صندوق اضطراری..."
                className="input-field"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">مبلغ کل هدف (تومان)</label>
              <input
                value={targetStr}
                onChange={(e) => setTargetStr(e.target.value)}
                className="input-field tnum font-bold"
                dir="ltr"
              />
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">پس‌انداز فعلی (تومان)</label>
              <input
                value={currentStr}
                onChange={(e) => setCurrentStr(e.target.value)}
                className="input-field tnum font-bold"
                dir="ltr"
              />
            </div>
            <div className="sm:col-span-2">
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">
                چقدر در ماه می‌تونی کنار بذاری؟ (تومان)
              </label>
              <input
                value={monthlySaveStr}
                onChange={(e) => setMonthlySaveStr(e.target.value)}
                className="input-field tnum font-bold"
                dir="ltr"
              />
            </div>
          </div>

          <div className="surface-inset flex flex-col justify-between p-4 lg:col-span-5">
            <div className="space-y-3">
              <div>
                <div className="text-[11px] text-[var(--text-muted)]">زمان رسیدن به هدف</div>
                <div className="tnum mt-1 text-2xl font-black text-emerald-400">
                  {savingsCalc.remaining === 0
                    ? 'همین الان رسیدی! 🎉'
                    : savingsCalc.monthsNeeded > 0
                    ? `${fmtDigits(savingsCalc.monthsNeeded, settings.persian_digits)} ماه دیگر`
                    : 'مبلغ ماهانه را وارد کنید'}
                </div>
              </div>

              <div className="space-y-1.5">
                <div className="flex justify-between text-[11px] text-[var(--text-secondary)]">
                  <span>پیشرفت فعلی</span>
                  <span className="tnum font-bold">{fmtDigits(savingsCalc.pct, settings.persian_digits)}٪</span>
                </div>
                <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                  <div className="h-full rounded-full bg-emerald-400 transition-all" style={{ width: `${savingsCalc.pct}%` }} />
                </div>
              </div>

              <div className="grid grid-cols-2 gap-2.5 border-t border-[var(--border-subtle)] pt-3 text-xs">
                <div>
                  <div className="text-[11px] text-[var(--text-muted)]">مبلغ باقیمانده</div>
                  <div className="tnum mt-0.5 font-bold">{fmtMoney(savingsCalc.remaining, 'IRT', settings)}</div>
                </div>
                <div>
                  <div className="text-[11px] text-[var(--text-muted)]">معادل پس‌انداز هفتگی</div>
                  <div className="tnum mt-0.5 font-bold text-indigo-400">
                    {fmtMoney(savingsCalc.weeklyNeeded, 'IRT', settings)}
                  </div>
                </div>
              </div>
            </div>

            <button
              type="button"
              disabled={savingAction || savingsCalc.target <= 0}
              onClick={addSavingsGoal}
              className="mt-4 flex w-full items-center justify-center gap-1.5 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-bold text-white hover:bg-emerald-400 transition cursor-pointer disabled:opacity-50"
            >
              <Plus className="h-3.5 w-3.5" />
              ثبت به‌عنوان هدف پس‌انداز
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
