import React, { useEffect, useRef, useState } from 'react';
import { ArrowDownLeft, ArrowLeftRight, ArrowUpRight, Camera, Loader2, Sparkles, Wand2, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { IS_CORPORATE_APP, IS_FREELANCE_APP } from '../lib/edition';
import { fmtMoney, toLatinDigits } from '../lib/format';
import type { MathEvalResult, ParsedPersianTx } from '../lib/types';
import { JalaliDatePicker } from './JalaliDatePicker';

export const QuickAddModal: React.FC = () => {
  const {
    quickAddOpen,
    setQuickAddOpen,
    quickAddDefaultKind,
    quickAddPreset,
    isPersonalMode,
    accounts,
    categories,
    projects,
    costCenters,
    settings,
    refreshAll,
    pushToast,
  } = useApp();

  const [kind, setKind] = useState<'expense' | 'income' | 'transfer'>(quickAddDefaultKind);
  const [nlpText, setNlpText] = useState('');
  const [nlpPreview, setNlpPreview] = useState<ParsedPersianTx | null>(null);

  const [title, setTitle] = useState('');
  const [amount, setAmount] = useState('');
  const [accountId, setAccountId] = useState('');
  const [toAccountId, setToAccountId] = useState('');
  const [toAmount, setToAmount] = useState('');
  const [categoryId, setCategoryId] = useState('');
  const [projectId, setProjectId] = useState('');
  const [costCenterId, setCostCenterId] = useState('');
  const [occurredAt, setOccurredAt] = useState('');
  const [notes, setNotes] = useState('');
  const [saving, setSaving] = useState(false);
  const [ocrLoading, setOcrLoading] = useState(false);
  const [ocrNotice, setOcrNotice] = useState('');
  const [mathPreview, setMathPreview] = useState<MathEvalResult | null>(null);
  const [error, setError] = useState('');
  const fileInputRef = useRef<HTMLInputElement>(null);

  const handleReceiptUpload = async (file: File) => {
    setOcrLoading(true);
    setOcrNotice('');
    setError('');
    try {
      const base64 = await new Promise<string>((resolve, reject) => {
        const reader = new FileReader();
        reader.onload = () => resolve(String(reader.result || ''));
        reader.onerror = () => reject(new Error('خواندن فایل تصویر ناموفق بود'));
        reader.readAsDataURL(file);
      });
      const res = await api.parseReceiptImage({
        image_base64: base64,
        mime_type: file.type || 'image/jpeg',
      });
      setOcrNotice(`${res.message} (${res.model_used})`);
      if (res.kind === 'income' || res.kind === 'expense') setKind(res.kind);
      if (res.amount) setAmount(String(res.amount));
      if (res.title) setTitle(res.title);
      if (res.matched_account_id) setAccountId(res.matched_account_id);
      if (res.matched_category_id) setCategoryId(res.matched_category_id);
      if (res.jalali_date) setOccurredAt(res.jalali_date);
      if (res.notes) setNotes(res.notes);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'خطا در تحلیل تصویر رسید');
    } finally {
      setOcrLoading(false);
    }
  };

  useEffect(() => {
    if (quickAddOpen) {
      setKind(quickAddDefaultKind);
      setNlpText('');
      setNlpPreview(null);
      setTitle(quickAddPreset?.title ?? '');
      setAmount(quickAddPreset?.amount ? String(quickAddPreset.amount) : '');
      setToAmount('');
      setNotes('');
      setError('');
      setOcrNotice('');
      setOccurredAt('');
      setProjectId('');
      if (quickAddPreset?.categoryId) {
        setCategoryId(quickAddPreset.categoryId);
      }
      const defAcc =
        (quickAddPreset?.accountId && accounts.find((a) => a.id === quickAddPreset.accountId)) ||
        accounts.find((a) => a.is_default) ||
        accounts[0];
      const secondAcc = accounts.find((a) => a.id !== defAcc?.id);
      setAccountId(defAcc?.id ?? '');
      setToAccountId(secondAcc?.id ?? '');
    }
  }, [quickAddOpen, quickAddDefaultKind, quickAddPreset, accounts]);

  useEffect(() => {
    if (kind !== 'transfer') {
      const matching = categories.filter((c) => c.kind === kind);
      if (!matching.some((c) => c.id === categoryId)) {
        setCategoryId(matching[0]?.id ?? '');
      }
    }
  }, [kind, categories, categoryId]);

  // Live Persian NLP parse
  useEffect(() => {
    if (!nlpText.trim() || nlpText.trim().length < 3) {
      setNlpPreview(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.parsePersian(nlpText.trim());
        setNlpPreview(res);
      } catch {
        setNlpPreview(null);
      }
    }, 220);
    return () => clearTimeout(timer);
  }, [nlpText]);

  // Live exact math expression evaluator (e.g. =450000*3 + 10%, 1.5m + 250k)
  const looksLikeMathExpr = (raw: string) =>
    /[+\-*/()%×÷kKmMbB]|هزار|میلیون|ملیون|میلیارد|ریال|^=/.test(raw.trim());

  useEffect(() => {
    const raw = amount.trim();
    if (!raw || !looksLikeMathExpr(raw)) {
      setMathPreview(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.evalMath(raw);
        setMathPreview(res);
      } catch {
        setMathPreview(null);
      }
    }, 180);
    return () => clearTimeout(timer);
  }, [amount]);

  const applyNlp = () => {
    if (!nlpPreview) return;
    setKind(nlpPreview.kind);
    if (nlpPreview.amount) setAmount(String(nlpPreview.amount));
    if (nlpPreview.title) setTitle(nlpPreview.title);
    if (nlpPreview.matched_account_id) setAccountId(nlpPreview.matched_account_id);
    if (nlpPreview.matched_to_account_id) setToAccountId(nlpPreview.matched_to_account_id);
    if (nlpPreview.matched_category_id) setCategoryId(nlpPreview.matched_category_id);
  };

  if (!quickAddOpen) return null;

  const selectedAccount = accounts.find((a) => a.id === accountId);
  const targetAccount = accounts.find((a) => a.id === toAccountId);
  const filteredCats = categories.filter((c) => c.kind === kind);

  const addQuickChip = (delta: number) => {
    const cur = Number(toLatinDigits(amount).replace(/,/g, '')) || 0;
    setAmount(String(cur + delta));
  };

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setError('');
    let numAmount = Number(toLatinDigits(amount).replace(/,/g, ''));
    if (looksLikeMathExpr(amount)) {
      try {
        const resolved = mathPreview ?? (await api.evalMath(amount.trim()));
        numAmount = resolved.rounded_irt;
      } catch (err) {
        setError(err instanceof Error ? err.message : 'عبارت ریاضی نامعتبر است.');
        return;
      }
    }
    if (!Number.isFinite(numAmount) || numAmount <= 0) {
      setError('لطفاً مبلغ معتبری وارد کنید.');
      return;
    }
    if (!accountId) {
      setError('لطفاً یک حساب انتخاب کنید.');
      return;
    }

    setSaving(true);
    try {
      if (kind === 'transfer') {
        if (!toAccountId || toAccountId === accountId) {
          setError('حساب مبدا و مقصد باید متفاوت باشند.');
          setSaving(false);
          return;
        }
        const parsedTo = toAmount ? Number(toLatinDigits(toAmount).replace(/,/g, '')) : undefined;
        await api.transferFunds({
          from_account_id: accountId,
          to_account_id: toAccountId,
          amount: numAmount,
          to_amount: parsedTo && parsedTo > 0 ? parsedTo : undefined,
          title: title.trim() || undefined,
          notes: notes.trim() || undefined,
          occurred_at: occurredAt.trim() || undefined,
        });
        pushToast('انتقال ثبت شد', `${fmtMoney(numAmount, selectedAccount?.currency, settings)} منتقل شد`, 'success');
      } else {
        const selectedProject = projects.find((p) => p.id === projectId);
        await api.createTransaction({
          kind,
          amount: numAmount,
          account_id: accountId,
          category_id: categoryId || undefined,
          project_id: IS_FREELANCE_APP ? projectId || undefined : undefined,
          client_id: IS_FREELANCE_APP ? selectedProject?.client_id || undefined : undefined,
          cost_center_id: IS_CORPORATE_APP ? costCenterId || undefined : undefined,
          title: title.trim() || (filteredCats.find((c) => c.id === categoryId)?.name ?? 'تراکنش جدید'),
          notes: notes.trim() || undefined,
          occurred_at: occurredAt.trim() || undefined,
        });
        pushToast(
          kind === 'income' ? 'درآمد ثبت شد' : 'هزینه ثبت شد',
          `${title.trim() || 'تراکنش'} • ${fmtMoney(numAmount, selectedAccount?.currency, settings)}`,
          'success'
        );
      }
      await refreshAll();
      setQuickAddOpen(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : 'خطا در ثبت تراکنش');
    } finally {
      setSaving(false);
    }
  };

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
      onClick={() => setQuickAddOpen(false)}
    >
      <div
        className="surface-card animate-in w-full max-w-xl overflow-hidden"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Header */}
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-8 w-8 items-center justify-center rounded-xl text-white">
              <Sparkles className="h-4 w-4" />
            </div>
            <div>
              <h2 className="text-sm font-bold">ثبت سریع تراکنش</h2>
              <p className="text-[11px] text-[var(--text-muted)]">به فارسی طبیعی بنویسید یا فرم زیر را تکمیل کنید</p>
            </div>
          </div>
          <button
            onClick={() => setQuickAddOpen(false)}
            className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <form onSubmit={handleSubmit} className="max-h-[82vh] space-y-4 overflow-y-auto p-5">
          {/* Natural Persian Smart Bar + Vision Receipt OCR */}
          <div className="rounded-2xl border border-indigo-500/25 bg-indigo-500/[0.06] p-3 space-y-2">
            <div className="flex items-center gap-2">
              <Wand2 className="h-4 w-4 shrink-0 text-indigo-400" />
              <input
                value={nlpText}
                onChange={(e) => setNlpText(e.target.value)}
                placeholder={
                  isPersonalMode
                    ? 'ورود هوشمند فارسی: مثلاً «۲۵۰ هزار تومن سوپرمارکت از بلوبانک» یا «واریز ۳۵ میلیون حقوق به ملی»'
                    : 'ورود هوشمند فارسی: مثلاً «۲۵۰ هزار تومن قهوه از بلوبانک» یا «دریافت ۱۵ میلیون پروژه آرتا به ملت»'
                }
                className="w-full bg-transparent text-xs text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none"
              />
              {nlpPreview?.amount && (
                <button
                  type="button"
                  onClick={applyNlp}
                  className="shrink-0 rounded-lg bg-indigo-500 px-2.5 py-1 text-[11px] font-semibold text-white hover:bg-indigo-400 cursor-pointer"
                >
                  اعمال
                </button>
              )}
              <input
                ref={fileInputRef}
                type="file"
                accept="image/*"
                className="hidden"
                onChange={(e) => {
                  const f = e.target.files?.[0];
                  if (f) handleReceiptUpload(f);
                  e.target.value = '';
                }}
              />
              <button
                type="button"
                disabled={ocrLoading}
                onClick={() => fileInputRef.current?.click()}
                title="اسکن تصویر رسید بانکی یا کارتخوان با مدل Vision (Ollama / GPT-4o / Gemini)"
                className="flex shrink-0 items-center gap-1 rounded-lg border border-indigo-400/35 bg-indigo-500/15 px-2.5 py-1 text-[11px] font-semibold text-indigo-300 hover:bg-indigo-500/25 cursor-pointer"
              >
                {ocrLoading ? <Loader2 className="h-3.5 w-3.5 animate-spin" /> : <Camera className="h-3.5 w-3.5" />}
                <span>اسکن رسید</span>
              </button>
            </div>
            {ocrNotice && (
              <div className="rounded-lg bg-emerald-500/10 px-2.5 py-1.5 text-[11px] text-emerald-400">{ocrNotice}</div>
            )}
            {nlpPreview && nlpPreview.amount && (
              <div className="mt-2 flex flex-wrap items-center gap-2 border-t border-indigo-500/15 pt-2 text-[11px] text-[var(--text-secondary)]">
                <span className="rounded-md bg-indigo-500/15 px-2 py-0.5 font-semibold text-indigo-300">
                  {nlpPreview.kind === 'income' ? 'درآمد' : nlpPreview.kind === 'transfer' ? 'انتقال' : 'هزینه'}
                </span>
                <span className="tnum font-bold text-[var(--text-primary)]">
                  {fmtMoney(nlpPreview.amount, nlpPreview.currency, settings)}
                </span>
                <span>• {nlpPreview.title}</span>
                {nlpPreview.account_hint && <span>• حساب: {nlpPreview.account_hint}</span>}
                {nlpPreview.matched_category_name && <span>• دسته: {nlpPreview.matched_category_name}</span>}
              </div>
            )}
          </div>

          {/* Kind Tabs */}
          <div className="grid grid-cols-3 gap-2 rounded-xl bg-[var(--bg-surface-2)] p-1">
            <button
              type="button"
              onClick={() => setKind('expense')}
              className={`flex items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-semibold transition cursor-pointer ${
                kind === 'expense'
                  ? 'bg-rose-500 text-white shadow-md shadow-rose-500/25'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              <ArrowUpRight className="h-4 w-4" />
              هزینه
            </button>
            <button
              type="button"
              onClick={() => setKind('income')}
              className={`flex items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-semibold transition cursor-pointer ${
                kind === 'income'
                  ? 'bg-emerald-500 text-white shadow-md shadow-emerald-500/25'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              <ArrowDownLeft className="h-4 w-4" />
              درآمد
            </button>
            <button
              type="button"
              onClick={() => setKind('transfer')}
              className={`flex items-center justify-center gap-1.5 rounded-lg py-2 text-xs font-semibold transition cursor-pointer ${
                kind === 'transfer'
                  ? 'bg-indigo-500 text-white shadow-md shadow-indigo-500/25'
                  : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
              }`}
            >
              <ArrowLeftRight className="h-4 w-4" />
              انتقال
            </button>
          </div>

          {/* Amount + Quick Chips */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
              مبلغ ({selectedAccount?.currency ?? 'IRT'})
            </label>
            <input
              value={amount}
              onChange={(e) => setAmount(e.target.value)}
              placeholder="مثلاً 350000 یا =450000*3 + 10% یا 1.5m + 250k"
              className="input-field tnum text-lg font-extrabold"
              dir="ltr"
              autoFocus
            />
            {mathPreview && mathPreview.rounded_irt > 0 && (
              <div className="mt-1.5 flex items-center justify-between rounded-lg border border-indigo-500/30 bg-indigo-500/10 px-3 py-1.5 text-xs">
                <span className="font-mono text-[11px] text-indigo-300" dir="ltr">
                  = {mathPreview.normalized_expr}
                </span>
                <button
                  type="button"
                  onClick={() => setAmount(String(mathPreview.rounded_irt))}
                  className="tnum font-black text-emerald-400 hover:underline cursor-pointer"
                >
                  = {fmtMoney(mathPreview.rounded_irt, selectedAccount?.currency ?? 'IRT', settings)} (اعمال عدد)
                </button>
              </div>
            )}
            {(!selectedAccount || selectedAccount.currency === 'IRT') && (
              <div className="mt-2 flex flex-wrap gap-1.5">
                {[100_000, 250_000, 500_000, 1_000_000, 5_000_000].map((val) => (
                  <button
                    key={val}
                    type="button"
                    onClick={() => addQuickChip(val)}
                    className="tnum rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:border-indigo-500/40 hover:text-[var(--text-primary)] cursor-pointer"
                  >
                    +{fmtMoney(val, 'IRT', settings).replace(' تومان', '')}
                  </button>
                ))}
              </div>
            )}
          </div>

          {/* Accounts */}
          <div className={`grid gap-3 ${kind === 'transfer' ? 'grid-cols-1 sm:grid-cols-2' : 'grid-cols-1 sm:grid-cols-2'}`}>
            <div>
              <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                {kind === 'transfer' ? 'حساب مبدا' : 'حساب / کارت بانکی'}
              </label>
              <select value={accountId} onChange={(e) => setAccountId(e.target.value)} className="input-field">
                {accounts.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name} ({fmtMoney(a.balance, a.currency, settings)})
                  </option>
                ))}
              </select>
            </div>

            {kind === 'transfer' ? (
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">حساب مقصد</label>
                <select value={toAccountId} onChange={(e) => setToAccountId(e.target.value)} className="input-field">
                  {accounts
                    .filter((a) => a.id !== accountId)
                    .map((a) => (
                      <option key={a.id} value={a.id}>
                        {a.name} ({a.currency})
                      </option>
                    ))}
                </select>
              </div>
            ) : (
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">عنوان تراکنش</label>
                <input
                  value={title}
                  onChange={(e) => setTitle(e.target.value)}
                  placeholder={
                    kind === 'income'
                      ? isPersonalMode
                        ? 'مثلاً حقوق ماهانه یا واریزی'
                        : 'مثلاً قسط دوم طراحی وب‌سایت'
                      : isPersonalMode
                      ? 'مثلاً خرید سوپرمارکت یا قهوه'
                      : 'مثلاً قهوه و جلسه کاری'
                  }
                  className="input-field"
                />
              </div>
            )}
          </div>

          {/* Cross-currency destination amount */}
          {kind === 'transfer' && selectedAccount && targetAccount && selectedAccount.currency !== targetAccount.currency && (
            <div>
              <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                مبلغ دریافتی در مقصد به {targetAccount.currency} (اختیاری — تبدیل خودکار بر اساس نرخ ارز)
              </label>
              <input
                value={toAmount}
                onChange={(e) => setToAmount(e.target.value)}
                placeholder="خالی بگذارید تا با نرخ سیستم محاسبه شود"
                className="input-field tnum"
                dir="ltr"
              />
            </div>
          )}

          {/* Category Pills */}
          {kind !== 'transfer' && (
            <div>
              <label className="mb-2 block text-xs font-medium text-[var(--text-secondary)]">دسته‌بندی</label>
              <div className="flex flex-wrap gap-2">
                {filteredCats.map((c) => {
                  const selected = categoryId === c.id;
                  return (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => setCategoryId(c.id)}
                      className={`flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs font-medium transition cursor-pointer ${
                        selected
                          ? 'border-indigo-500 bg-indigo-500/15 text-[var(--text-primary)]'
                          : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:border-[var(--border-strong)]'
                      }`}
                    >
                      <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: c.color }} />
                      {c.name}
                    </button>
                  );
                })}
              </div>
            </div>
          )}

          {/* Optional Project (Freelance only) / Cost Center (Corporate only) + Jalali Date */}
          <div className={`grid grid-cols-1 gap-3 ${(IS_FREELANCE_APP || IS_CORPORATE_APP) && kind !== 'transfer' ? 'sm:grid-cols-2' : ''}`}>
            {IS_FREELANCE_APP && kind !== 'transfer' && (
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  اتصال به پروژه فریلنسری (اختیاری)
                </label>
                <select value={projectId} onChange={(e) => setProjectId(e.target.value)} className="input-field">
                  <option value="">بدون پروژه</option>
                  {projects.map((p) => (
                    <option key={p.id} value={p.id}>
                      {p.title} ({p.client_name})
                    </option>
                  ))}
                </select>
              </div>
            )}
            {IS_CORPORATE_APP && kind !== 'transfer' && (
              <div>
                <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                  مرکز هزینه سازمانی (اختیاری)
                </label>
                <select value={costCenterId} onChange={(e) => setCostCenterId(e.target.value)} className="input-field">
                  <option value="">عمومی / بدون مرکز هزینه</option>
                  {costCenters.map((cc) => (
                    <option key={cc.id} value={cc.id}>
                      {cc.code} — {cc.name}
                    </option>
                  ))}
                </select>
              </div>
            )}
            <div>
              <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">
                تاریخ شمسی (تقویم تعاملی)
              </label>
              <JalaliDatePicker
                value={occurredAt}
                onChange={setOccurredAt}
                persianDigits={settings.persian_digits}
              />
            </div>
          </div>

          {/* Notes */}
          <div>
            <label className="mb-1.5 block text-xs font-medium text-[var(--text-secondary)]">یادداشت (اختیاری)</label>
            <input
              value={notes}
              onChange={(e) => setNotes(e.target.value)}
              placeholder={isPersonalMode ? 'توضیحات تکمیلی یا شماره پیگیری...' : 'توضیحات تکمیلی، شماره پیگیری یا نام کارفرما...'}
              className="input-field"
            />
          </div>

          {error && (
            <div className="rounded-xl border border-rose-500/30 bg-rose-500/10 px-3.5 py-2.5 text-xs font-medium text-rose-400">
              {error}
            </div>
          )}

          <div className="flex items-center justify-end gap-2 pt-2">
            <button type="button" onClick={() => setQuickAddOpen(false)} className="btn-ghost">
              انصراف
            </button>
            <button type="submit" disabled={saving} className="btn-primary min-w-[140px]">
              {saving ? 'در حال ثبت...' : kind === 'transfer' ? 'انجام انتقال' : 'ثبت تراکنش'}
            </button>
          </div>
        </form>
      </div>
    </div>
  );
};
