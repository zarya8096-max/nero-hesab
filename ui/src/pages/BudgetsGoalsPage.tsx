import React, { useEffect, useState } from 'react';
import { AlertTriangle, CheckCircle2, PieChart, Plus, Sparkles, Target, Trash2, TrendingDown, TrendingUp, X } from 'lucide-react';
import { BudgetWizardModal } from '../components/BudgetWizardModal';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type { Budget, SavingsGoal } from '../lib/types';

export const BudgetsGoalsPage: React.FC = () => {
  const { categories, settings, isPersonalMode, monthComparison, refreshAll, refreshTrigger, pushToast } = useApp();
  const [budgets, setBudgets] = useState<Budget[]>([]);
  const [goals, setGoals] = useState<SavingsGoal[]>([]);
  const [wizardOpen, setWizardOpen] = useState(false);

  const [bdgModal, setBdgModal] = useState(false);
  const [bdgCat, setBdgCat] = useState('');
  const [bdgLimit, setBdgLimit] = useState('');

  const [goalModal, setGoalModal] = useState(false);
  const [gTitle, setGTitle] = useState('');
  const [gTarget, setGTarget] = useState('');
  const [gCurrent, setGCurrent] = useState('0');
  const [gDate, setGDate] = useState('');

  const [contribGoal, setContribGoal] = useState<SavingsGoal | null>(null);
  const [contribAmt, setContribAmt] = useState('');

  useEffect(() => {
    Promise.all([api.listBudgets(), api.listGoals()])
      .then(([b, g]) => {
        setBudgets(b);
        setGoals(g);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  const expenseCats = categories.filter((c) => c.kind === 'expense');

  const saveBudget = async (e: React.FormEvent) => {
    e.preventDefault();
    const limit = Number(toLatinDigits(bdgLimit).replace(/,/g, ''));
    if (!bdgCat || !limit || limit <= 0) return;
    await api.setBudget({ category_id: bdgCat, limit_amount: limit });
    setBdgModal(false);
    setBdgLimit('');
    pushToast('بودجه ماهانه ذخیره شد', fmtMoney(limit, 'IRT', settings), 'success');
    await refreshAll();
  };

  const saveGoal = async (e: React.FormEvent) => {
    e.preventDefault();
    const target = Number(toLatinDigits(gTarget).replace(/,/g, ''));
    const cur = Number(toLatinDigits(gCurrent).replace(/,/g, '')) || 0;
    if (!gTitle.trim() || !target || target <= 0) return;
    await api.createGoal({
      title: gTitle.trim(),
      target_amount: target,
      current_amount: cur,
      target_date: gDate.trim() || undefined,
    });
    setGoalModal(false);
    setGTitle('');
    setGTarget('');
    setGCurrent('0');
    setGDate('');
    pushToast('هدف پس‌انداز جدید ثبت شد', gTitle, 'success');
    await refreshAll();
  };

  const doContribute = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!contribGoal) return;
    const amt = Number(toLatinDigits(contribAmt).replace(/,/g, ''));
    if (!amt || amt <= 0) return;
    await api.contributeGoal(contribGoal.id, amt);
    pushToast('پس‌انداز افزایش یافت', `${contribGoal.title} (+${fmtMoney(amt, contribGoal.currency, settings)})`, 'success');
    setContribGoal(null);
    setContribAmt('');
    await refreshAll();
  };

  const totalBudget = budgets.reduce((s, b) => s + b.limit_amount, 0);
  const totalSpent = budgets.reduce((s, b) => s + b.spent_amount, 0);

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Monthly Budgets Section */}
      <div className="space-y-4">
        <div className="surface-card flex flex-wrap items-center justify-between gap-4 p-5">
          <div className="flex items-center gap-3">
            <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-400">
              <PieChart className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">بودجه‌بندی ماه جاری شمسی</h2>
              <p className="tnum mt-0.5 text-xs text-[var(--text-secondary)]">
                مصرف شده: <b>{fmtMoney(totalSpent, 'IRT', settings)}</b> از کل سقف{' '}
                <b>{fmtMoney(totalBudget, 'IRT', settings)}</b>
              </p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            {isPersonalMode && (
              <button
                onClick={() => setWizardOpen(true)}
                className="flex items-center gap-1.5 rounded-xl border border-emerald-500/35 bg-emerald-500/12 px-3 py-2 text-xs font-bold text-emerald-400 hover:bg-emerald-500/20 transition cursor-pointer"
              >
                <Sparkles className="h-3.5 w-3.5" />
                دستیار بودجه ۵۰/۳۰/۲۰
              </button>
            )}
            <button
              onClick={() => {
                setBdgCat(expenseCats[0]?.id ?? '');
                setBdgModal(true);
              }}
              className="btn-primary !text-xs"
            >
              <Plus className="h-4 w-4" />
              تنظیم بودجه جدید
            </button>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {budgets.map((b) => {
            const barColor =
              b.status === 'exceeded' ? '#f43f5e' : b.status === 'warning' ? '#f59e0b' : '#10b981';
            return (
              <div key={b.id} className="surface-card surface-card-hover p-5 space-y-3.5">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex items-center gap-2.5">
                    <span className="h-3.5 w-3.5 rounded-full" style={{ backgroundColor: b.category_color }} />
                    <span className="text-sm font-bold">{b.category_name}</span>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <span
                      className={`tnum inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[11px] font-bold ${
                        b.status === 'exceeded'
                          ? 'bg-rose-500/15 text-rose-400'
                          : b.status === 'warning'
                            ? 'bg-amber-500/15 text-amber-400'
                            : 'bg-emerald-500/15 text-emerald-400'
                      }`}
                    >
                      {b.status === 'exceeded' ? <AlertTriangle className="h-3 w-3" /> : <CheckCircle2 className="h-3 w-3" />}
                      {fmtDigits(b.percent_used, settings.persian_digits)}٪
                    </span>
                    <button
                      type="button"
                      title="حذف بودجه"
                      onClick={async () => {
                        if (!confirm(`بودجه ماهانه «${b.category_name}» حذف شود؟`)) return;
                        await api.deleteBudget(b.id);
                        pushToast('بودجه حذف شد', b.category_name, 'info');
                        await refreshAll();
                      }}
                      className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                <div className="h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                  <div
                    className="h-full rounded-full transition-all duration-500"
                    style={{ width: `${Math.min(100, b.percent_used)}%`, backgroundColor: barColor }}
                  />
                </div>

                <div className="flex items-center justify-between text-xs">
                  <span className="tnum text-[var(--text-secondary)]">
                    خرج شده: <b className="text-[var(--text-primary)]">{fmtMoney(b.spent_amount, b.currency, settings)}</b>
                  </span>
                  <span className="tnum text-[var(--text-muted)]">
                    سقف: {fmtMoney(b.limit_amount, b.currency, settings)}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      </div>

      {/* Month-over-Month Personal Spending Comparison */}
      {isPersonalMode && monthComparison.length > 0 && (
        <div className="surface-card p-5 space-y-3">
          <div>
            <h2 className="text-sm font-bold">مقایسه مخارج این ماه با ماه قبل</h2>
            <p className="text-[11px] text-[var(--text-muted)]">
              ببینید در کدام دسته‌ها خرجتان نسبت به ماه گذشته کم یا زیاد شده است
            </p>
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {monthComparison.slice(0, 6).map((m) => {
              const up = m.delta_irt > 0;
              return (
                <div key={m.category_id} className="surface-inset p-3.5 space-y-2">
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex items-center gap-2 min-w-0">
                      <span className="h-2.5 w-2.5 shrink-0 rounded-full" style={{ backgroundColor: m.category_color }} />
                      <span className="truncate text-xs font-bold">{m.category_name}</span>
                    </div>
                    <span
                      className={`tnum inline-flex items-center gap-0.5 rounded-full px-2 py-0.5 text-[10px] font-bold ${
                        up ? 'bg-rose-500/15 text-rose-400' : 'bg-emerald-500/15 text-emerald-400'
                      }`}
                    >
                      {up ? <TrendingUp className="h-3 w-3" /> : <TrendingDown className="h-3 w-3" />}
                      {up ? '+' : ''}
                      {fmtDigits(m.delta_percent, settings.persian_digits)}٪
                    </span>
                  </div>
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="tnum text-[var(--text-primary)] font-bold">
                      این ماه: {fmtMoney(m.current_month_irt, 'IRT', settings)}
                    </span>
                    <span className="tnum text-[var(--text-muted)]">
                      ماه قبل: {fmtMoney(m.previous_month_irt, 'IRT', settings)}
                    </span>
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {/* Savings Goals Section */}
      <div className="space-y-4">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Target className="h-5 w-5 text-emerald-400" />
            <h2 className="text-sm font-bold">اهداف پس‌انداز و برنامه‌ریزی آینده</h2>
          </div>
          <button onClick={() => setGoalModal(true)} className="btn-ghost !text-xs">
            <Plus className="h-4 w-4 text-emerald-400" />
            هدف جدید
          </button>
        </div>

        <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
          {goals.map((g) => (
            <div key={g.id} className="surface-card surface-card-hover p-5 flex flex-col justify-between gap-4">
              <div>
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <h3 className="text-sm font-bold">{g.title}</h3>
                    {g.jalali_target_date && (
                      <div className="tnum mt-1 text-[11px] text-[var(--text-muted)]">
                        تاریخ هدف: {fmtDigits(g.jalali_target_date, settings.persian_digits)}
                      </div>
                    )}
                  </div>
                  <div className="flex items-center gap-1.5">
                    <span
                      className="tnum rounded-xl px-2.5 py-1 text-xs font-extrabold"
                      style={{ backgroundColor: `${g.color}20`, color: g.color }}
                    >
                      {fmtDigits(g.percent_complete, settings.persian_digits)}٪
                    </span>
                    <button
                      type="button"
                      title="حذف هدف پس‌انداز"
                      onClick={async () => {
                        if (!confirm(`هدف پس‌انداز «${g.title}» حذف شود؟`)) return;
                        await api.deleteGoal(g.id);
                        pushToast('هدف پس‌انداز حذف شد', g.title, 'info');
                        await refreshAll();
                      }}
                      className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                <div className="mt-4 h-2.5 w-full overflow-hidden rounded-full bg-[var(--bg-surface-2)]">
                  <div
                    className="h-full rounded-full transition-all duration-500"
                    style={{ width: `${g.percent_complete}%`, backgroundColor: g.color }}
                  />
                </div>

                <div className="mt-3 flex justify-between text-xs">
                  <span className="tnum font-bold">{fmtMoney(g.current_amount, g.currency, settings)}</span>
                  <span className="tnum text-[var(--text-muted)]">از {fmtMoney(g.target_amount, g.currency, settings)}</span>
                </div>
                {g.notes && <p className="mt-2 text-[11px] text-[var(--text-muted)]">{g.notes}</p>}
              </div>

              <button
                onClick={() => {
                  setContribGoal(g);
                  setContribAmt('5000000');
                }}
                className="btn-ghost w-full !text-xs"
              >
                <TrendingUp className="h-3.5 w-3.5 text-emerald-400" />
                افزایش پس‌انداز این هدف
              </button>
            </div>
          ))}
        </div>
      </div>

      {/* 50/30/20 Auto-Budget Wizard */}
      <BudgetWizardModal open={wizardOpen} onClose={() => setWizardOpen(false)} />

      {/* Budget Modal */}
      {bdgModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setBdgModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">تنظیم سقف بودجه ماهانه</h3><button onClick={() => setBdgModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={saveBudget} className="space-y-3">
              <select value={bdgCat} onChange={(e) => setBdgCat(e.target.value)} className="input-field">
                {expenseCats.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
              </select>
              <input required value={bdgLimit} onChange={(e) => setBdgLimit(e.target.value)} placeholder="سقف بودجه به تومان (مثلاً 5000000)" className="input-field tnum" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setBdgModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره بودجه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Goal Modal */}
      {goalModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setGoalModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">ایجاد هدف پس‌انداز جدید</h3><button onClick={() => setGoalModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={saveGoal} className="space-y-3">
              <input required value={gTitle} onChange={(e) => setGTitle(e.target.value)} placeholder="عنوان هدف (مثلاً خرید آیفون / صندوق اضطراری)" className="input-field" />
              <input required value={gTarget} onChange={(e) => setGTarget(e.target.value)} placeholder="مبلغ هدف (تومان)" className="input-field tnum" dir="ltr" />
              <input value={gCurrent} onChange={(e) => setGCurrent(e.target.value)} placeholder="مبلغ فعلی پس‌انداز شده" className="input-field tnum" dir="ltr" />
              <JalaliDatePicker value={gDate} onChange={setGDate} persianDigits={settings.persian_digits} placeholder="تاریخ هدف شمسی (اختیاری)" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setGoalModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت هدف</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Contribute Goal Modal */}
      {contribGoal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setContribGoal(null)}>
          <div className="surface-card animate-in w-full max-w-sm p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-bold">افزایش پس‌انداز «{contribGoal.title}»</h3>
            <form onSubmit={doContribute} className="space-y-3">
              <input required value={contribAmt} onChange={(e) => setContribAmt(e.target.value)} placeholder="مبلغ واریزی" className="input-field tnum font-bold" dir="ltr" />
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setContribGoal(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت واریز</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
