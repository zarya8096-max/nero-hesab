import React, { useEffect, useState } from 'react';
import { Plus, Trash2, Users, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';

export const SplitExpenseModal: React.FC = () => {
  const { splitModalOpen, setSplitModalOpen, accounts, categories, settings, refreshAll, pushToast } = useApp();
  const [title, setTitle] = useState('');
  const [totalStr, setTotalStr] = useState('');
  const [accountId, setAccountId] = useState('');
  const [categoryId, setCategoryId] = useState('cat_exp_fun');
  const [friends, setFriends] = useState<string[]>(['علی', 'مهدی']);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (splitModalOpen && accounts.length > 0 && !accountId) {
      setAccountId((accounts.find((a) => a.is_default) ?? accounts[0]).id);
    }
  }, [splitModalOpen, accounts, accountId]);

  if (!splitModalOpen) return null;

  const totalAmount = Math.max(0, Number(toLatinDigits(totalStr).replace(/,/g, '')) || 0);
  const validFriends = friends.map((f) => f.trim()).filter(Boolean);
  const totalPeople = validFriends.length + 1; // + user themselves
  const eachShare = totalPeople > 0 ? Math.round(totalAmount / totalPeople) : 0;

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!title.trim() || totalAmount <= 0 || !accountId) return;
    setSaving(true);
    try {
      const res = await api.recordSplitExpense({
        title: title.trim(),
        total_amount: totalAmount,
        my_share: eachShare,
        account_id: accountId,
        category_id: categoryId || undefined,
        participants: validFriends.map((name) => ({ name, share_amount: eachShare })),
      });
      pushToast(
        'دُنگ ثبت شد!',
        `خرج ثبت شد و ${fmtDigits(res.receivables_created, settings.persian_digits)} طلب از دوستان در بخش بدهی/طلب ذخیره شد`,
        'success'
      );
      setTitle('');
      setTotalStr('');
      setSplitModalOpen(false);
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت ناموفق بود', 'error');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
      onClick={() => setSplitModalOpen(false)}
    >
      <div className="surface-card animate-in w-full max-w-lg overflow-hidden" onClick={(e) => e.stopPropagation()}>
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400">
              <Users className="h-4.5 w-4.5" />
            </div>
            <div>
              <h3 className="text-sm font-bold">تقسیم دُنگ و خرج مشترک</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                کل صورتحساب رو از کارتت کم می‌کنه و سهم هر نفر رو خودکار تو بخش «طلب‌ها» می‌ذاره!
              </p>
            </div>
          </div>
          <button onClick={() => setSplitModalOpen(false)} className="cursor-pointer text-[var(--text-muted)]">
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="space-y-4 p-5">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">بابت چه موضوعی؟</label>
              <input
                required
                value={title}
                onChange={(e) => setTitle(e.target.value)}
                placeholder="مثلاً شام رستوران / سفر شمال"
                className="input-field"
                autoFocus
              />
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">مبلغ کل پرداخت‌شده (تومان)</label>
              <input
                required
                value={totalStr}
                onChange={(e) => setTotalStr(e.target.value)}
                placeholder="مثلاً 1800000"
                className="input-field tnum font-bold"
                dir="ltr"
              />
            </div>
          </div>

          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">از کدام کارت پرداخت کردید؟</label>
              <select value={accountId} onChange={(e) => setAccountId(e.target.value)} className="input-field">
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">دسته‌بندی</label>
              <select value={categoryId} onChange={(e) => setCategoryId(e.target.value)} className="input-field">
                {categories
                  .filter((c) => c.kind === 'expense')
                  .map((c) => (
                    <option key={c.id} value={c.id}>
                      {c.name}
                    </option>
                  ))}
              </select>
            </div>
          </div>

          {/* Friends list */}
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <label className="text-xs font-bold">همراه‌ها (به‌جز خودتان)</label>
              <button
                type="button"
                onClick={() => setFriends((prev) => [...prev, ''])}
                className="flex items-center gap-1 text-xs font-semibold text-emerald-400 hover:text-emerald-300 cursor-pointer"
              >
                <Plus className="h-3.5 w-3.5" />
                افزودن نفر
              </button>
            </div>
            <div className="space-y-2 max-h-36 overflow-y-auto">
              {friends.map((f, idx) => (
                <div key={idx} className="flex items-center gap-2">
                  <input
                    value={f}
                    onChange={(e) =>
                      setFriends((prev) => prev.map((x, i) => (i === idx ? e.target.value : x)))
                    }
                    placeholder={`نام نفر ${fmtDigits(idx + 1, settings.persian_digits)}`}
                    className="input-field !py-1.5 !text-xs flex-1"
                  />
                  <span className="tnum text-xs font-bold text-emerald-400 shrink-0">
                    {fmtMoney(eachShare, 'IRT', settings)}
                  </span>
                  <button
                    type="button"
                    onClick={() => setFriends((prev) => prev.filter((_, i) => i !== idx))}
                    className="p-1 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))}
            </div>
          </div>

          {/* Live Summary */}
          <div className="rounded-2xl border border-emerald-500/30 bg-emerald-500/10 p-3.5 flex flex-wrap items-center justify-between gap-2 text-xs">
            <span>
              تقسیم بین <b className="tnum">{fmtDigits(totalPeople, settings.persian_digits)} نفر</b> (شامل خودتان)
            </span>
            <span className="tnum text-sm font-black text-emerald-400">
              سهم هر نفر: {fmtMoney(eachShare, 'IRT', settings)}
            </span>
          </div>

          <div className="flex justify-end gap-2">
            <button type="button" onClick={() => setSplitModalOpen(false)} className="btn-ghost">
              انصراف
            </button>
            <button type="submit" disabled={saving || totalAmount <= 0} className="btn-primary">
              {saving ? 'در حال ثبت...' : 'ثبت دُنگ و طلب از دوستان'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
