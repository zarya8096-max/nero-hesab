import React, { useEffect, useState } from 'react';
import { ArrowLeftRight, Check, Coins, Plus, RefreshCw, ShieldCheck, Trash2, X } from 'lucide-react';
import { BankCard } from '../components/BankCard';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtMoney, toLatinDigits } from '../lib/format';
import type { IranValidationResult } from '../lib/types';

const COLORS = [
  { id: 'sky', label: 'آبی بلو', dot: '#0ea5e9' },
  { id: 'rose', label: 'قرمز ملت', dot: '#e11d48' },
  { id: 'emerald', label: 'زمردی سامان', dot: '#10b981' },
  { id: 'violet', label: 'بنفش تتر', dot: '#7c3aed' },
  { id: 'amber', label: 'طلایی نقدی', dot: '#f59e0b' },
  { id: 'indigo', label: 'نیلی نِرو', dot: '#6366f1' },
  { id: 'slate', label: 'کربنی مشکی', dot: '#334155' },
];

export const AccountsPage: React.FC = () => {
  const { accounts, rates, settings, openQuickAdd, refreshAll, pushToast } = useApp();
  const [modalOpen, setModalOpen] = useState(false);
  const [name, setName] = useState('');
  const [accountType, setAccountType] = useState('bank_card');
  const [currency, setCurrency] = useState('IRT');
  const [initialBalance, setInitialBalance] = useState('0');
  const [bankName, setBankName] = useState('');
  const [cardNumber, setCardNumber] = useState('');
  const [sheba, setSheba] = useState('');
  const [color, setColor] = useState('indigo');
  const [saving, setSaving] = useState(false);
  const [cardCheck, setCardCheck] = useState<IranValidationResult | null>(null);
  const [shebaCheck, setShebaCheck] = useState<IranValidationResult | null>(null);

  const [rateEdits, setRateEdits] = useState<Record<string, string>>({});

  useEffect(() => {
    const digits = toLatinDigits(cardNumber).replace(/\D/g, '');
    if (digits.length < 16) {
      setCardCheck(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.validateIran(digits, 'card');
        setCardCheck(res);
        if (res.valid && res.bank_name && !bankName.trim()) {
          setBankName(res.bank_name);
        }
      } catch {
        setCardCheck(null);
      }
    }, 180);
    return () => clearTimeout(timer);
  }, [cardNumber, bankName]);

  useEffect(() => {
    const norm = toLatinDigits(sheba).replace(/[^0-9a-zA-Z]/g, '');
    if (norm.length < 24) {
      setShebaCheck(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        const res = await api.validateIran(norm, 'sheba');
        setShebaCheck(res);
        if (res.valid && res.bank_name && !bankName.trim()) {
          setBankName(res.bank_name);
        }
      } catch {
        setShebaCheck(null);
      }
    }, 180);
    return () => clearTimeout(timer);
  }, [sheba, bankName]);

  const createAcc = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!name.trim()) return;
    setSaving(true);
    try {
      await api.createAccount({
        name: name.trim(),
        account_type: accountType,
        currency,
        initial_balance: Number(toLatinDigits(initialBalance).replace(/,/g, '')) || 0,
        bank_name: bankName.trim() || undefined,
        card_number: cardNumber.trim() || undefined,
        sheba: sheba.trim() || undefined,
        color,
      });
      pushToast('حساب جدید اضافه شد', name.trim(), 'success');
      setModalOpen(false);
      setName('');
      setBankName('');
      setCardNumber('');
      setSheba('');
      setInitialBalance('0');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت ناموفق', 'error');
    } finally {
      setSaving(false);
    }
  };

  const saveRate = async (cur: string) => {
    const val = Number(toLatinDigits(rateEdits[cur] ?? '').replace(/,/g, ''));
    if (!val || val <= 0) return;
    await api.upsertRate(cur, val);
    pushToast('نرخ ارز بروزرسانی شد', `۱ ${cur} = ${fmtMoney(val, 'IRT', settings)}`, 'success');
    setRateEdits((prev) => {
      const copy = { ...prev };
      delete copy[cur];
      return copy;
    });
    await refreshAll();
  };

  const totalIrt = accounts.reduce((s, a) => s + a.balance_irt, 0);

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* Header strip */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div>
          <div className="text-xs text-[var(--text-muted)]">جمع کل موجودی حساب‌ها و کیف‌پول‌ها</div>
          <div className="tnum mt-1 text-3xl font-black">{fmtMoney(totalIrt, 'IRT', settings)}</div>
        </div>
        <div className="flex items-center gap-2.5">
          <button onClick={() => openQuickAdd('transfer')} className="btn-ghost">
            <ArrowLeftRight className="h-4 w-4 text-indigo-400" />
            انتقال / تبدیل ارز
          </button>
          <button onClick={() => setModalOpen(true)} className="btn-primary">
            <Plus className="h-4 w-4" />
            افزودن کارت / کیف‌پول
          </button>
        </div>
      </div>

      {/* Bank Cards Grid */}
      <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
        {accounts.map((acc) => (
          <div key={acc.id} className="group relative">
            <BankCard account={acc} settings={settings} />
            <button
              onClick={async () => {
                if (!confirm(`حساب «${acc.name}» حذف یا بایگانی شود؟`)) return;
                await api.deleteAccount(acc.id);
                pushToast('حساب حذف/بایگانی شد', acc.name, 'info');
                await refreshAll();
              }}
              title="حذف یا بایگانی حساب"
              className="opacity-0 group-hover:opacity-100 absolute top-3 left-3 z-20 flex h-7 w-7 items-center justify-center rounded-lg bg-black/40 text-white/80 hover:bg-rose-500 hover:text-white transition cursor-pointer"
            >
              <Trash2 className="h-3.5 w-3.5" />
            </button>
          </div>
        ))}
      </div>

      {/* Multi-Currency Exchange Rates Manager */}
      <div className="surface-card p-5">
        <div className="mb-4 flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-violet-500/15 text-violet-400">
              <Coins className="h-4.5 w-4.5" />
            </div>
            <div>
              <h3 className="text-sm font-bold">نرخ ارز، طلا و سکه به تومان</h3>
              <p className="text-[11px] text-[var(--text-muted)]">
                برای محاسبه لحظه‌ای ارزش دارایی طلا، سکه، دلار و تتر — قابل بروزرسانی دستی یا توسط ایجنت محلی
              </p>
            </div>
          </div>
          <RefreshCw className="h-4 w-4 text-[var(--text-muted)]" />
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
          {rates
            .filter((r) => r.currency !== 'IRT' && r.currency !== 'IRR')
            .map((r) => (
              <div key={r.currency} className="surface-inset p-3.5 space-y-2.5">
                <div className="flex items-center justify-between">
                  <span className="font-mono text-sm font-extrabold text-indigo-400">
                    {r.currency === 'GOLD18'
                      ? 'طلای ۱۸ عیار (گرم)'
                      : r.currency === 'COIN'
                      ? 'سکه امامی'
                      : r.currency}
                  </span>
                  <span className="text-[10px] text-[var(--text-muted)]">به تومان</span>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    value={rateEdits[r.currency] ?? String(r.rate_to_irt)}
                    onChange={(e) => setRateEdits((prev) => ({ ...prev, [r.currency]: e.target.value }))}
                    className="input-field tnum !py-1.5 !text-xs font-bold"
                    dir="ltr"
                  />
                  {rateEdits[r.currency] !== undefined && (
                    <button
                      onClick={() => saveRate(r.currency)}
                      className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-emerald-500 text-white hover:bg-emerald-400 cursor-pointer"
                    >
                      <Check className="h-4 w-4" />
                    </button>
                  )}
                </div>
              </div>
            ))}
        </div>
      </div>

      {/* Add Account Modal */}
      {modalOpen && (
        <div
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm"
          onClick={() => setModalOpen(false)}
        >
          <div className="surface-card animate-in w-full max-w-lg overflow-hidden" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
              <h3 className="text-sm font-bold">افزودن کارت بانکی یا کیف‌پول جدید</h3>
              <button onClick={() => setModalOpen(false)} className="text-[var(--text-muted)] cursor-pointer">
                <X className="h-4 w-4" />
              </button>
            </div>
            <form onSubmit={createAcc} className="space-y-4 p-5">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">نام حساب</label>
                  <input
                    required
                    value={name}
                    onChange={(e) => setName(e.target.value)}
                    placeholder="مثلاً کارت بلوبانک"
                    className="input-field"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">نوع حساب</label>
                  <select value={accountType} onChange={(e) => setAccountType(e.target.value)} className="input-field">
                    <option value="bank_card">کارت بانکی</option>
                    <option value="savings">حساب پس‌انداز</option>
                    <option value="crypto">کیف‌پول رمزارز / تتر</option>
                    <option value="fx">حساب ارزی</option>
                    <option value="cash">صندوق نقدی</option>
                  </select>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">واحد پول</label>
                  <select value={currency} onChange={(e) => setCurrency(e.target.value)} className="input-field">
                    <option value="IRT">تومان ایران (IRT)</option>
                    <option value="GOLD18">طلای ۱۸ عیار — گرم (GOLD18)</option>
                    <option value="COIN">سکه تمام امامی (COIN)</option>
                    <option value="USDT">تتر (USDT)</option>
                    <option value="USD">دلار آمریکا (USD)</option>
                    <option value="EUR">یورو (EUR)</option>
                    <option value="AED">درهم امارات (AED)</option>
                  </select>
                </div>
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">موجودی اولیه</label>
                  <input
                    value={initialBalance}
                    onChange={(e) => setInitialBalance(e.target.value)}
                    className="input-field tnum"
                    dir="ltr"
                  />
                </div>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">نام بانک / شبکه (اختیاری)</label>
                  <input
                    value={bankName}
                    onChange={(e) => setBankName(e.target.value)}
                    placeholder="مثلاً بانک ملت / TRC20"
                    className="input-field"
                  />
                </div>
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">شماره کارت (اختیاری)</label>
                  <input
                    value={cardNumber}
                    onChange={(e) => setCardNumber(e.target.value)}
                    placeholder="6219-8619-...."
                    className="input-field tnum"
                    dir="ltr"
                  />
                  {cardCheck && (
                    <div
                      className={`mt-1 flex items-center gap-1 text-[10px] font-bold ${
                        cardCheck.valid ? 'text-emerald-400' : 'text-rose-400'
                      }`}
                    >
                      <ShieldCheck className="h-3 w-3 shrink-0" />
                      <span>{cardCheck.message_fa}</span>
                    </div>
                  )}
                </div>
              </div>

              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">شماره شبا (اختیاری)</label>
                <input
                  value={sheba}
                  onChange={(e) => setSheba(e.target.value)}
                  placeholder="IR..."
                  className="input-field font-mono"
                  dir="ltr"
                />
                {shebaCheck && (
                  <div
                    className={`mt-1 flex items-center gap-1 text-[10px] font-bold ${
                      shebaCheck.valid ? 'text-emerald-400' : 'text-rose-400'
                    }`}
                  >
                    <ShieldCheck className="h-3 w-3 shrink-0" />
                    <span>{shebaCheck.message_fa}</span>
                  </div>
                )}
              </div>

              <div>
                <label className="mb-2 block text-xs text-[var(--text-secondary)]">طرح رنگی کارت</label>
                <div className="flex flex-wrap gap-2">
                  {COLORS.map((c) => (
                    <button
                      key={c.id}
                      type="button"
                      onClick={() => setColor(c.id)}
                      className={`flex items-center gap-1.5 rounded-xl border px-3 py-1.5 text-xs transition cursor-pointer ${
                        color === c.id
                          ? 'border-indigo-400 bg-indigo-500/15 font-bold'
                          : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)]'
                      }`}
                    >
                      <span className="h-3 w-3 rounded-full" style={{ backgroundColor: c.dot }} />
                      {c.label}
                    </button>
                  ))}
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setModalOpen(false)} className="btn-ghost">
                  انصراف
                </button>
                <button type="submit" disabled={saving} className="btn-primary">
                  {saving ? 'در حال ذخیره...' : 'ایجاد حساب'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
