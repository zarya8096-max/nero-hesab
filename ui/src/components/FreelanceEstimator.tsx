import React, { useMemo, useState } from 'react';
import { Calculator, Copy, Plus } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';

export const FreelanceEstimator: React.FC = () => {
  const { clients, rates, settings, refreshAll, pushToast } = useApp();
  const usdRate = rates.find((r) => r.currency === 'USD')?.rate_to_irt ?? 82_500;

  const [targetMonthlyStr, setTargetMonthlyStr] = useState('90000000');
  const [overheadStr, setOverheadStr] = useState('15000000');
  const [taxPctStr, setTaxPctStr] = useState('10');
  const [billableHoursPerMonthStr, setBillableHoursPerMonthStr] = useState('110');

  // Project quote estimator
  const [projTitle, setProjTitle] = useState('');
  const [projHoursStr, setProjHoursStr] = useState('60');
  const [complexity, setComplexity] = useState('1.15');
  const [bufferPctStr, setBufferPctStr] = useState('15');
  const [creating, setCreating] = useState(false);

  const calc = useMemo(() => {
    const target = Math.max(0, Number(toLatinDigits(targetMonthlyStr).replace(/,/g, '')) || 0);
    const overhead = Math.max(0, Number(toLatinDigits(overheadStr).replace(/,/g, '')) || 0);
    const taxPct = Math.max(0, Math.min(50, Number(toLatinDigits(taxPctStr)) || 0));
    const hrsPerMonth = Math.max(10, Number(toLatinDigits(billableHoursPerMonthStr)) || 100);

    const grossNeeded = (target + overhead) / Math.max(0.1, 1 - taxPct / 100);
    const hourlyIrt = Math.round(grossNeeded / hrsPerMonth / 10_000) * 10_000;
    const hourlyUsd = Number((hourlyIrt / Math.max(1, usdRate)).toFixed(1));

    const pHrs = Math.max(1, Number(toLatinDigits(projHoursStr)) || 1);
    const mult = Number(complexity) || 1;
    const buf = 1 + Math.max(0, Number(toLatinDigits(bufferPctStr)) || 0) / 100;
    const quoteIrt = Math.round((hourlyIrt * pHrs * mult * buf) / 100_000) * 100_000;
    const quoteUsd = Math.round(quoteIrt / Math.max(1, usdRate));
    const taxReserve = Math.round((quoteIrt * taxPct) / 100);

    return { hourlyIrt, hourlyUsd, quoteIrt, quoteUsd, taxReserve, pHrs };
  }, [targetMonthlyStr, overheadStr, taxPctStr, billableHoursPerMonthStr, projHoursStr, complexity, bufferPctStr, usdRate]);

  const copyProposalText = () => {
    const text = [
      `پیشنهاد قیمت پروژه: ${projTitle.trim() || 'پروژه تخصصی'}`,
      `• برآورد زمان اجرا: ${fmtDigits(calc.pHrs, settings.persian_digits)} ساعت کاری`,
      `• مبلغ پیشنهادی قرارداد: ${fmtMoney(calc.quoteIrt, 'IRT', settings)} (معادل $${fmtDigits(calc.quoteUsd, settings.persian_digits)})`,
      `• نحوه تسویه پیشنهادی: ۴۰٪ پیش‌پرداخت، ۳۰٪ تحویل فاز میانی، ۳۰٪ تحویل نهایی`,
      `• ارائه‌دهنده: ${settings.freelancer_name} — ${settings.freelancer_title}`,
    ].join('\n');
    navigator.clipboard?.writeText(text);
    pushToast('متن پیشنهاد قیمت کپی شد', 'آماده ارسال در تلگرام یا ایمیل برای کارفرما', 'success');
  };

  const createProjectFromQuote = async () => {
    if (!clients[0]) {
      pushToast('ابتدا یک کارفرما ثبت کنید', 'از تب کارفرمایان حداقل یک کارفرما اضافه کنید', 'error');
      return;
    }
    setCreating(true);
    try {
      await api.createProject({
        client_id: clients[0].id,
        title: projTitle.trim() || 'پروژه برآورد شده جدید',
        contract_amount: calc.quoteIrt,
        currency: 'IRT',
        description: `برآورد ${calc.pHrs} ساعت × نرخ ساعتی ${calc.hourlyIrt.toLocaleString()} تومان`,
      });
      pushToast('پروژه جدید ساخته شد', `${projTitle || 'پروژه جدید'} به لیست پروژه‌ها اضافه شد`, 'success');
      setProjTitle('');
      await refreshAll();
    } finally {
      setCreating(false);
    }
  };

  return (
    <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
      {/* Left: Hourly Rate & Overhead Inputs */}
      <div className="surface-card p-5 space-y-4 lg:col-span-6">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-indigo-500/15 text-indigo-400">
            <Calculator className="h-4.5 w-4.5" />
          </div>
          <div>
            <h3 className="text-sm font-bold">محاسبه‌گر نرخ ساعتی واقعی فریلنسر</h3>
            <p className="text-[11px] text-[var(--text-muted)]">
              با لحاظ هزینه‌های ثابت، ساعات قابل‌فاکتور و ذخیره مالیات/بیمه
            </p>
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">درآمد خالص هدف ماهانه (تومان)</label>
            <input value={targetMonthlyStr} onChange={(e) => setTargetMonthlyStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
          </div>
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">هزینه‌های ثابت ماهانه (ابزار، سرور، فضا)</label>
            <input value={overheadStr} onChange={(e) => setOverheadStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
          </div>
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">ساعات قابل‌فاکتور در ماه</label>
            <input value={billableHoursPerMonthStr} onChange={(e) => setBillableHoursPerMonthStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
          </div>
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">ذخیره مالیات و بیمه (٪)</label>
            <input value={taxPctStr} onChange={(e) => setTaxPctStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
          </div>
        </div>

        <div className="rounded-2xl border border-indigo-500/30 bg-indigo-500/10 p-4 flex items-center justify-between">
          <div>
            <div className="text-[11px] text-indigo-300">حداقل نرخ ساعتی استاندارد شما</div>
            <div className="tnum mt-1 text-2xl font-black text-indigo-300">
              {fmtMoney(calc.hourlyIrt, 'IRT', settings)} / ساعت
            </div>
          </div>
          <div className="text-left" dir="ltr">
            <div className="text-[10px] text-[var(--text-muted)]">معادل دلاری</div>
            <div className="tnum text-lg font-extrabold text-emerald-400">${calc.hourlyUsd}/hr</div>
          </div>
        </div>
      </div>

      {/* Right: Project Quote Generator */}
      <div className="surface-card flex flex-col justify-between p-5 space-y-4 lg:col-span-6">
        <div className="space-y-3">
          <h3 className="text-sm font-bold">قیمت‌گذاری پروژه و تولید پیشنهاد قیمت فارسی</h3>
          <input
            value={projTitle}
            onChange={(e) => setProjTitle(e.target.value)}
            placeholder="عنوان پروژه (مثلاً طراحی اپلیکیشن فروشگاه آنلاین)"
            className="input-field"
          />
          <div className="grid grid-cols-3 gap-2.5">
            <div>
              <label className="mb-1 block text-[11px] text-[var(--text-secondary)]">برآورد ساعت</label>
              <input value={projHoursStr} onChange={(e) => setProjHoursStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
            </div>
            <div>
              <label className="mb-1 block text-[11px] text-[var(--text-secondary)]">سختی / فوری</label>
              <select value={complexity} onChange={(e) => setComplexity(e.target.value)} className="input-field !text-xs">
                <option value="1">معمولی (×۱)</option>
                <option value="1.15">تخصصی (×۱.۱۵)</option>
                <option value="1.35">پیچیده / فوری (×۱.۳۵)</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-[11px] text-[var(--text-secondary)]">حاشیه ریسک (٪)</label>
              <input value={bufferPctStr} onChange={(e) => setBufferPctStr(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
            </div>
          </div>

          <div className="surface-inset p-4 space-y-2">
            <div className="flex items-center justify-between">
              <span className="text-xs text-[var(--text-secondary)]">قیمت پیشنهادی پروژه:</span>
              <span className="tnum text-xl font-black text-emerald-400">{fmtMoney(calc.quoteIrt, 'IRT', settings)}</span>
            </div>
            <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
              <span>معادل دلاری / تتری:</span>
              <span className="tnum font-bold" dir="ltr">${calc.quoteUsd} USDT</span>
            </div>
            <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
              <span>ذخیره پیشنهادی مالیات/بیمه ({fmtDigits(taxPctStr, settings.persian_digits)}٪):</span>
              <span className="tnum font-bold text-amber-400">{fmtMoney(calc.taxReserve, 'IRT', settings)}</span>
            </div>
          </div>
        </div>

        <div className="flex flex-wrap gap-2">
          <button type="button" onClick={copyProposalText} className="btn-ghost flex-1 justify-center !text-xs">
            <Copy className="h-3.5 w-3.5 text-indigo-400" />
            کپی متن پیشنهاد قیمت فارسی
          </button>
          <button
            type="button"
            disabled={creating}
            onClick={createProjectFromQuote}
            className="btn-primary flex-1 justify-center !text-xs"
          >
            <Plus className="h-3.5 w-3.5" />
            ساخت پروژه از این برآورد
          </button>
        </div>
      </div>
    </div>
  );
};
