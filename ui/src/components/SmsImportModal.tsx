import React, { useState } from 'react';
import { Check, MessageSquareText, Sparkles, Upload, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney } from '../lib/format';
import type { ParsedSmsItem } from '../lib/types';

const SAMPLE_SMS = `بانک ملت
برداشت: 14,500,000 ریال
حساب: 4456
مانده: 82,300,000 ریال
1405/09/25

---

بلوبانک
خرید 380,000 تومان از کافه ویونا
مانده: 28,070,000 تومان

---

بانک سامان
واریز: 250,000,000 ریال
بابت: تسویه پروژه طراحی رابط کاربری
مانده: 170,000,000 ریال`;

interface EditableRow extends ParsedSmsItem {
  selected: boolean;
}

export const SmsImportModal: React.FC = () => {
  const { smsModalOpen, setSmsModalOpen, accounts, categories, settings, refreshAll, pushToast } = useApp();
  const [rawText, setRawText] = useState('');
  const [rows, setRows] = useState<EditableRow[]>([]);
  const [parsing, setParsing] = useState(false);
  const [importing, setImporting] = useState(false);

  if (!smsModalOpen) return null;

  const handleParse = async (textOverride?: string) => {
    const t = (textOverride ?? rawText).trim();
    if (!t) return;
    setParsing(true);
    try {
      const parsed = await api.parseSmsBulk(t);
      setRows(parsed.map((p) => ({ ...p, selected: true })));
      if (parsed.length === 0) {
        pushToast('تراکنشی شناسایی نشد', 'مطمئن شوید مبلغ و متن پیامک بانکی کامل باشد', 'error');
      }
    } catch (err) {
      pushToast('خطا در تحلیل پیامک', err instanceof Error ? err.message : 'نامشخص', 'error');
    } finally {
      setParsing(false);
    }
  };

  const handleImport = async () => {
    const selected = rows.filter((r) => r.selected && r.amount_irt > 0 && r.matched_account_id);
    if (selected.length === 0) return;
    setImporting(true);
    try {
      const transfers = selected.filter(
        (r) => r.kind === 'transfer' && r.matched_to_account_id && r.matched_to_account_id !== r.matched_account_id
      );
      const regular = selected.filter((r) => r.kind !== 'transfer');

      let committedCount = 0;
      if (regular.length > 0) {
        const payload = regular.map((r) => ({
          kind: r.kind,
          amount: r.amount_irt,
          account_id: r.matched_account_id!,
          category_id: r.matched_category_id || undefined,
          title: r.title,
          occurred_at: r.occurred_at,
          notes: `ورود خودکار از پیامک ${r.bank_detected || 'بانکی'}${r.original_unit === 'IRR' ? ' (تبدیل خودکار ریال به تومان)' : ''}`,
          tags: ['پیامک بانکی'],
        }));
        const res = await api.importTransactionsBatch(payload, 'ورود دسته‌ای پیامک‌های بانکی');
        committedCount += res.executed;
      }

      for (const tr of transfers) {
        await api.transferFunds({
          from_account_id: tr.matched_account_id!,
          to_account_id: tr.matched_to_account_id!,
          amount: tr.amount_irt,
          title: tr.title,
          occurred_at: tr.occurred_at,
          notes: 'جفت‌سازی خودکار انتقال بین‌حسابی از پیامک بانکی',
        });
        committedCount += 1;
      }

      pushToast(
        'پیامک‌های بانکی ثبت شدند',
        `${fmtDigits(committedCount, settings.persian_digits)} تراکنش با موفقیت به حساب‌ها اعمال شد`,
        'success'
      );
      setRawText('');
      setRows([]);
      setSmsModalOpen(false);
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت دسته‌ای', err instanceof Error ? err.message : 'نامشخص', 'error');
    } finally {
      setImporting(false);
    }
  };

  const selectedCount = rows.filter((r) => r.selected).length;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm"
      onClick={() => setSmsModalOpen(false)}
    >
      <div
        className="surface-card animate-in flex max-h-[88vh] w-full max-w-3xl flex-col overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <MessageSquareText className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">ورود دسته‌ای پیامک‌های بانکی ایران</h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                تبدیل خودکار ریال به تومان (÷۱۰)، تشخیص بانک و کارت، تاریخ شمسی و دسته‌بندی هوشمند
              </p>
            </div>
          </div>
          <button onClick={() => setSmsModalOpen(false)} className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer">
            <X className="h-4.5 w-4.5" />
          </button>
        </div>

        <div className="flex-1 space-y-4 overflow-y-auto p-5">
          <div className="space-y-2">
            <div className="flex items-center justify-between">
              <label className="text-xs font-semibold text-[var(--text-secondary)]">
                یک یا چند پیامک بانکی را اینجا Paste کنید (بین پیامک‌ها یک خط خالی یا --- بگذارید):
              </label>
              <button
                type="button"
                onClick={() => {
                  setRawText(SAMPLE_SMS);
                  handleParse(SAMPLE_SMS);
                }}
                className="text-xs font-semibold text-indigo-400 hover:underline cursor-pointer"
              >
                امتحان با نمونه پیامک ملت، بلو و سامان
              </button>
            </div>
            <textarea
              value={rawText}
              onChange={(e) => setRawText(e.target.value)}
              rows={5}
              placeholder="متن پیامک بانک ملت، بلوبانک، سامان، ملی، پاسارگاد، تجارت..."
              className="input-field text-xs leading-6"
            />
            <div className="flex justify-end">
              <button
                type="button"
                onClick={() => handleParse()}
                disabled={parsing || !rawText.trim()}
                className="btn-primary !py-2 !text-xs"
              >
                <Sparkles className="h-3.5 w-3.5" />
                {parsing ? 'در حال تحلیل...' : 'تحلیل هوشمند پیامک‌ها'}
              </button>
            </div>
          </div>

          {rows.length > 0 && (
            <div className="space-y-2.5">
              <div className="flex items-center justify-between text-xs font-bold">
                <span>پیش‌نمایش تراکنش‌های استخراج‌شده ({fmtDigits(rows.length, settings.persian_digits)} مورد)</span>
                <span className="text-[11px] font-normal text-[var(--text-muted)]">پیش از ثبت می‌توانید هر ردیف را ویرایش کنید</span>
              </div>

              <div className="space-y-2.5">
                {rows.map((r, idx) => (
                  <div
                    key={idx}
                    className={`surface-inset p-3.5 space-y-2.5 transition ${
                      r.selected ? 'border-indigo-500/35' : 'opacity-50'
                    }`}
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="flex items-center gap-2">
                        <input
                          type="checkbox"
                          checked={r.selected}
                          onChange={(e) =>
                            setRows(rows.map((x, i) => (i === idx ? { ...x, selected: e.target.checked } : x)))
                          }
                          className="accent-indigo-500 h-4 w-4 cursor-pointer"
                        />
                        <span
                          className={`rounded-md px-2 py-0.5 text-[10px] font-bold ${
                            r.kind === 'transfer'
                              ? 'bg-violet-500/15 text-violet-400'
                              : r.kind === 'income'
                              ? 'bg-emerald-500/15 text-emerald-400'
                              : 'bg-rose-500/15 text-rose-400'
                          }`}
                        >
                          {r.kind === 'transfer'
                            ? 'انتقال بین‌حسابی (جفت‌شده)'
                            : r.kind === 'income'
                            ? 'واریز (درآمد)'
                            : 'برداشت (هزینه)'}
                        </span>
                        {r.bank_detected && (
                          <span className="rounded-md bg-indigo-500/15 px-2 py-0.5 text-[10px] font-semibold text-indigo-400">
                            {r.bank_detected}
                          </span>
                        )}
                        {r.original_unit === 'IRR' && (
                          <span className="rounded-md bg-amber-500/15 px-2 py-0.5 text-[10px] font-semibold text-amber-400">
                            ریال ← تومان
                          </span>
                        )}
                      </div>
                      <span className="tnum text-sm font-black">
                        {fmtMoney(r.amount_irt, 'IRT', settings)}
                      </span>
                    </div>

                    <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                      <input
                        value={r.title}
                        onChange={(e) =>
                          setRows(rows.map((x, i) => (i === idx ? { ...x, title: e.target.value } : x)))
                        }
                        className="input-field !py-1.5 !text-xs"
                        placeholder="عنوان تراکنش"
                      />
                      <select
                        value={r.matched_account_id ?? ''}
                        onChange={(e) =>
                          setRows(rows.map((x, i) => (i === idx ? { ...x, matched_account_id: e.target.value } : x)))
                        }
                        className="input-field !py-1.5 !text-xs"
                      >
                        {accounts.map((a) => (
                          <option key={a.id} value={a.id}>{a.name}</option>
                        ))}
                      </select>
                      {r.kind === 'transfer' ? (
                        <select
                          value={r.matched_to_account_id ?? ''}
                          onChange={(e) =>
                            setRows(rows.map((x, i) => (i === idx ? { ...x, matched_to_account_id: e.target.value } : x)))
                          }
                          className="input-field !py-1.5 !text-xs"
                        >
                          {accounts
                            .filter((a) => a.id !== r.matched_account_id)
                            .map((a) => (
                              <option key={a.id} value={a.id}>مقصد: {a.name}</option>
                            ))}
                        </select>
                      ) : (
                        <select
                          value={r.matched_category_id ?? ''}
                          onChange={(e) =>
                            setRows(rows.map((x, i) => (i === idx ? { ...x, matched_category_id: e.target.value } : x)))
                          }
                          className="input-field !py-1.5 !text-xs"
                        >
                          {categories
                            .filter((c) => c.kind === r.kind)
                            .map((c) => (
                              <option key={c.id} value={c.id}>{c.name}</option>
                            ))}
                        </select>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>

        <div className="flex items-center justify-between border-t border-[var(--border-subtle)] px-5 py-3.5">
          <span className="text-xs text-[var(--text-muted)]">
            {rows.length > 0 ? `${fmtDigits(selectedCount, settings.persian_digits)} مورد برای ثبت انتخاب شده` : 'آماده تحلیل'}
          </span>
          <div className="flex items-center gap-2">
            <button onClick={() => setSmsModalOpen(false)} className="btn-ghost !text-xs">بستن</button>
            <button
              onClick={handleImport}
              disabled={importing || selectedCount === 0}
              className="btn-primary !text-xs"
            >
              {importing ? <Upload className="h-3.5 w-3.5 animate-bounce" /> : <Check className="h-3.5 w-3.5" />}
              {importing ? 'در حال ثبت...' : `ثبت ${fmtDigits(selectedCount, settings.persian_digits)} تراکنش`}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
};
