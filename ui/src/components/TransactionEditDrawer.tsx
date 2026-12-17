import React, { useEffect, useState } from 'react';
import { Bot, Save, Trash2, User, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { IS_CORPORATE_APP, IS_FREELANCE_APP } from '../lib/edition';
import { fmtDigits, toLatinDigits } from '../lib/format';
import { JalaliDatePicker } from './JalaliDatePicker';

export const TransactionEditDrawer: React.FC = () => {
  const { editingTx, setEditingTx, accounts, categories, projects, costCenters, settings, refreshAll, pushToast } = useApp();
  const [title, setTitle] = useState('');
  const [amount, setAmount] = useState('');
  const [accountId, setAccountId] = useState('');
  const [categoryId, setCategoryId] = useState('');
  const [projectId, setProjectId] = useState('');
  const [costCenterId, setCostCenterId] = useState('');
  const [jalaliDate, setJalaliDate] = useState('');
  const [notes, setNotes] = useState('');
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (editingTx) {
      setTitle(editingTx.title);
      setAmount(String(editingTx.amount));
      setAccountId(editingTx.account_id);
      setCategoryId(editingTx.category_id ?? '');
      setProjectId(editingTx.project_id ?? '');
      setCostCenterId(editingTx.cost_center_id ?? '');
      setJalaliDate(editingTx.jalali_date);
      setNotes(editingTx.notes ?? '');
    }
  }, [editingTx]);

  if (!editingTx) return null;

  const isTransfer = editingTx.kind === 'transfer';

  const handleSave = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      const body: Record<string, unknown> = {
        title: title.trim(),
        notes: notes.trim(),
        occurred_at: jalaliDate || undefined,
      };
      if (!isTransfer) {
        body.amount = Number(toLatinDigits(amount).replace(/,/g, ''));
        body.account_id = accountId;
        body.category_id = categoryId || undefined;
        if (IS_FREELANCE_APP) body.project_id = projectId || undefined;
        if (IS_CORPORATE_APP) body.cost_center_id = costCenterId || undefined;
      }
      await api.updateTransaction(editingTx.id, body);
      pushToast('تراکنش ویرایش شد', 'موجودی حساب به‌طور خودکار هماهنگ شد', 'success');
      setEditingTx(null);
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ویرایش', err instanceof Error ? err.message : 'نامشخص', 'error');
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!confirm(`تراکنش «${editingTx.title}» حذف شود؟ موجودی حساب به حالت قبل برمی‌گردد.`)) return;
    try {
      await api.deleteTransaction(editingTx.id);
      pushToast('تراکنش حذف شد', editingTx.title, 'info');
      setEditingTx(null);
      await refreshAll();
    } catch (err) {
      pushToast('امکان حذف نیست', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
    }
  };

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/50 backdrop-blur-xs" onClick={() => setEditingTx(null)}>
      <div
        className="flex h-full w-full max-w-md flex-col border-r border-[var(--border-strong)] bg-[var(--bg-sidebar)] shadow-2xl"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div>
            <h3 className="text-sm font-bold">جزئیات و ویرایش تراکنش</h3>
            <div className="mt-0.5 flex items-center gap-1.5 text-[11px] text-[var(--text-muted)]">
              {editingTx.source === 'human_ui' ? <User className="h-3 w-3" /> : <Bot className="h-3 w-3 text-indigo-400" />}
              <span>ثبت‌شده توسط {editingTx.actor_name}</span>
              <span>•</span>
              <span className="font-mono" dir="ltr">{editingTx.id}</span>
            </div>
          </div>
          <button onClick={() => setEditingTx(null)} className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
            <X className="h-4.5 w-4.5" />
          </button>
        </div>

        <form onSubmit={handleSave} className="flex-1 space-y-4 overflow-y-auto p-5">
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">عنوان تراکنش</label>
            <input required value={title} onChange={(e) => setTitle(e.target.value)} className="input-field" />
          </div>

          {!isTransfer && (
            <>
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">مبلغ ({editingTx.currency})</label>
                <input required value={amount} onChange={(e) => setAmount(e.target.value)} className="input-field tnum text-base font-extrabold" dir="ltr" />
              </div>

              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">حساب / کارت بانکی</label>
                <select value={accountId} onChange={(e) => setAccountId(e.target.value)} className="input-field">
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.name} ({a.currency})</option>
                  ))}
                </select>
              </div>

              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">دسته‌بندی</label>
                <select value={categoryId} onChange={(e) => setCategoryId(e.target.value)} className="input-field">
                  <option value="">بدون دسته</option>
                  {categories
                    .filter((c) => c.kind === editingTx.kind)
                    .map((c) => (
                      <option key={c.id} value={c.id}>{c.name}</option>
                    ))}
                </select>
              </div>

              {IS_FREELANCE_APP && (
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">اتصال به پروژه فریلنسری</label>
                  <select value={projectId} onChange={(e) => setProjectId(e.target.value)} className="input-field">
                    <option value="">بدون پروژه</option>
                    {projects.map((p) => (
                      <option key={p.id} value={p.id}>{p.title} ({p.client_name})</option>
                    ))}
                  </select>
                </div>
              )}

              {IS_CORPORATE_APP && (
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">مرکز هزینه سازمانی</label>
                  <select value={costCenterId} onChange={(e) => setCostCenterId(e.target.value)} className="input-field">
                    <option value="">عمومی / بدون مرکز هزینه</option>
                    {costCenters.map((cc) => (
                      <option key={cc.id} value={cc.id}>{cc.code} — {cc.name}</option>
                    ))}
                  </select>
                </div>
              )}
            </>
          )}

          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">تاریخ شمسی</label>
            <JalaliDatePicker value={jalaliDate} onChange={setJalaliDate} persianDigits={settings.persian_digits} />
          </div>

          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">یادداشت</label>
            <textarea value={notes} onChange={(e) => setNotes(e.target.value)} rows={3} className="input-field" />
          </div>

          <div className="surface-inset p-3 text-[11px] text-[var(--text-muted)] space-y-1">
            <div>منبع ثبت: <b className="text-[var(--text-secondary)]">{editingTx.source}</b></div>
            <div className="tnum">تاریخ میلادی: {fmtDigits(editingTx.occurred_at, false)}</div>
          </div>

          <div className="flex items-center justify-between pt-3 border-t border-[var(--border-subtle)]">
            <button
              type="button"
              onClick={handleDelete}
              className="flex items-center gap-1.5 rounded-xl bg-rose-500/10 px-3 py-2 text-xs font-bold text-rose-400 hover:bg-rose-500/20 cursor-pointer"
            >
              <Trash2 className="h-3.5 w-3.5" />
              حذف تراکنش
            </button>
            <div className="flex items-center gap-2">
              <button type="button" onClick={() => setEditingTx(null)} className="btn-ghost !text-xs">بستن</button>
              <button type="submit" disabled={saving} className="btn-primary !text-xs">
                <Save className="h-3.5 w-3.5" />
                {saving ? 'در حال ذخیره...' : 'ذخیره تغییرات'}
              </button>
            </div>
          </div>
        </form>
      </div>
    </div>
  );
};
