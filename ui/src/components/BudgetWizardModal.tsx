import React, { useState } from 'react';
import { Sparkles, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtMoney, toLatinDigits } from '../lib/format';

export const BudgetWizardModal: React.FC<{ open: boolean; onClose: () => void }> = ({ open, onClose }) => {
  const { settings, refreshAll, pushToast } = useApp();
  const [incomeStr, setIncomeStr] = useState('40000000');
  const [saving, setSaving] = useState(false);

  if (!open) return null;

  const income = Math.max(0, Number(toLatinDigits(incomeStr).replace(/,/g, '')) || 0);
  const needs = Math.round(income * 0.5);
  const wants = Math.round(income * 0.3);
  const savings = Math.round(income * 0.2);

  const handleApply = async (e: React.FormEvent) => {
    e.preventDefault();
    if (income <= 0) return;
    setSaving(true);
    try {
      await api.apply503020Budgets(income);
      pushToast(
        'بودجه ۵۰/۳۰/۲۰ اعمال شد!',
        `سقف ۷ دسته و «خرج مجاز امروز» بر اساس ${fmtMoney(income, 'IRT', settings)} تنظیم شد`,
        'success'
      );
      onClose();
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={onClose}>
      <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2">
            <Sparkles className="h-4.5 w-4.5 text-emerald-400" />
            <h3 className="text-sm font-bold">دستیار هوشمند بودجه‌بندی ۵۰ / ۳۰ / ۲۰</h3>
          </div>
          <button onClick={onClose} className="cursor-pointer">
            <X className="h-4 w-4" />
          </button>
        </div>

        <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
          درآمد ماهانه‌ت رو بزن تا نِرو شخصی به‌طور استاندارد ۵۰٪ برای نیازهای ضروری (مسکن، خوراک، رفت‌وآمد، سلامت)، ۳۰٪ برای خواسته‌ها و ۲۰٪ برای پس‌انداز کنار بذاره!
        </p>

        <form onSubmit={handleApply} className="space-y-4">
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">درآمد خالص ماهانه شما (تومان)</label>
            <input
              required
              value={incomeStr}
              onChange={(e) => setIncomeStr(e.target.value)}
              className="input-field tnum text-base font-extrabold"
              dir="ltr"
              autoFocus
            />
          </div>

          <div className="grid grid-cols-3 gap-2 text-center">
            <div className="rounded-xl border border-indigo-500/25 bg-indigo-500/10 p-3">
              <div className="text-[10px] font-bold text-indigo-300">۵۰٪ نیاز ضروری</div>
              <div className="tnum mt-1 text-xs font-black">{fmtMoney(needs, 'IRT', settings)}</div>
            </div>
            <div className="rounded-xl border border-amber-500/25 bg-amber-500/10 p-3">
              <div className="text-[10px] font-bold text-amber-300">۳۰٪ تفریح و خرید</div>
              <div className="tnum mt-1 text-xs font-black">{fmtMoney(wants, 'IRT', settings)}</div>
            </div>
            <div className="rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-3">
              <div className="text-[10px] font-bold text-emerald-300">۲۰٪ پس‌انداز</div>
              <div className="tnum mt-1 text-xs font-black">{fmtMoney(savings, 'IRT', settings)}</div>
            </div>
          </div>

          <div className="flex justify-end gap-2 pt-1">
            <button type="button" onClick={onClose} className="btn-ghost">
              انصراف
            </button>
            <button type="submit" disabled={saving || income <= 0} className="btn-primary">
              {saving ? 'در حال اعمال...' : 'اعمال بودجه خودکار'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
