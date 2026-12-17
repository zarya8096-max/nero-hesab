import type { AppSettings } from './types';

const FA_DIGITS = ['۰', '۱', '۲', '۳', '۴', '۵', '۶', '۷', '۸', '۹'];

export function toPersianDigits(input: string | number): string {
  return String(input).replace(/\d/g, (d) => FA_DIGITS[Number(d)] ?? d);
}

export function toLatinDigits(input: string): string {
  return input
    .replace(/[۰-۹]/g, (d) => String(d.charCodeAt(0) - 0x06f0))
    .replace(/[٠-٩]/g, (d) => String(d.charCodeAt(0) - 0x0660))
    .replace(/[٬،]/g, ',');
}

export function fmtDigits(input: string | number, persian = true): string {
  return persian ? toPersianDigits(input) : String(input);
}

export function fmtNumber(val: number, persian = true, decimals = 0): string {
  if (!Number.isFinite(val)) return fmtDigits('0', persian);
  const abs = Math.abs(val);
  const fixed = decimals > 0 ? abs.toFixed(decimals) : Math.round(abs).toString();
  const [intPart, decPart] = fixed.split('.');
  const sep = persian ? '٬' : ',';
  const withSep = intPart.replace(/\B(?=(\d{3})+(?!\d))/g, sep);
  const combined = decPart && Number(decPart) > 0 ? `${withSep}.${decPart}` : withSep;
  const signed = val < 0 ? `-${combined}` : combined;
  return fmtDigits(signed, persian);
}

export function fmtMoney(
  amount: number,
  currency = 'IRT',
  settings?: Partial<AppSettings>,
  showSign = false
): string {
  const persian = settings?.persian_digits ?? true;
  const displayUnit = settings?.currency_display ?? 'IRT';
  const cur = (currency || 'IRT').toUpperCase();
  const sign = showSign && amount > 0 ? '+' : '';

  if (cur === 'IRT') {
    if (displayUnit === 'IRR') {
      return `${sign}${fmtNumber(amount * 10, persian, 0)} ریال`;
    }
    return `${sign}${fmtNumber(amount, persian, 0)} تومان`;
  }
  if (cur === 'IRR') {
    return `${sign}${fmtNumber(amount, persian, 0)} ریال`;
  }
  if (cur === 'USD') {
    return `${sign}$${fmtNumber(amount, persian, 2)}`;
  }
  if (cur === 'USDT') {
    return `${sign}${fmtNumber(amount, persian, 2)} تتر`;
  }
  if (cur === 'EUR') {
    return `${sign}€${fmtNumber(amount, persian, 2)}`;
  }
  if (cur === 'AED') {
    return `${sign}${fmtNumber(amount, persian, 2)} درهم`;
  }
  if (cur === 'GOLD18') {
    return `${sign}${fmtNumber(amount, persian, 2)} گرم طلا`;
  }
  if (cur === 'COIN') {
    return `${sign}${fmtNumber(amount, persian, 2)} سکه`;
  }
  return `${sign}${fmtNumber(amount, persian, 2)} ${cur}`;
}

export function fmtCompactToman(amount: number, persian = true): string {
  const abs = Math.abs(amount);
  let out: string;
  if (abs >= 1_000_000_000) {
    out = `${(amount / 1_000_000_000).toFixed(1)} م.د`;
  } else if (abs >= 1_000_000) {
    const v = amount / 1_000_000;
    out = `${Number.isInteger(v) ? v : v.toFixed(1)} م`;
  } else if (abs >= 1_000) {
    out = `${Math.round(amount / 1_000)} ه`;
  } else {
    out = `${Math.round(amount)}`;
  }
  return fmtDigits(out, persian);
}

export function fmtCardNumber(card?: string | null, persian = true): string {
  if (!card) return '';
  const digits = toLatinDigits(card).replace(/\D/g, '');
  const grouped = digits.replace(/(\d{4})(?=\d)/g, '$1  ');
  return fmtDigits(grouped || card, persian);
}

export function relativeTimeFa(iso: string, persian = true): string {
  const diffSec = Math.max(0, Math.floor((Date.now() - new Date(iso).getTime()) / 1000));
  if (diffSec < 60) return 'لحظاتی پیش';
  if (diffSec < 3600) return `${fmtDigits(Math.floor(diffSec / 60), persian)} دقیقه پیش`;
  if (diffSec < 86400) return `${fmtDigits(Math.floor(diffSec / 3600), persian)} ساعت پیش`;
  return `${fmtDigits(Math.floor(diffSec / 86400), persian)} روز پیش`;
}

export function cardGradientStyle(color: string): string {
  switch (color) {
    case 'sky':
      return 'linear-gradient(135deg, #0ea5e9 0%, #2563eb 55%, #1e3a8a 100%)';
    case 'rose':
      return 'linear-gradient(135deg, #e11d48 0%, #be123c 55%, #4c0519 100%)';
    case 'emerald':
      return 'linear-gradient(135deg, #10b981 0%, #047857 55%, #064e3b 100%)';
    case 'violet':
      return 'linear-gradient(135deg, #7c3aed 0%, #4f46e5 55%, #1e1b4b 100%)';
    case 'amber':
      return 'linear-gradient(135deg, #f59e0b 0%, #d97706 55%, #78350f 100%)';
    case 'slate':
      return 'linear-gradient(135deg, #334155 0%, #1e293b 55%, #0f172a 100%)';
    default:
      return 'linear-gradient(135deg, #6366f1 0%, #4338ca 55%, #1e1b4b 100%)';
  }
}

export const POLICY_LABELS: Record<string, { label: string; desc: string; badgeClass: string }> = {
  read_only: {
    label: 'فقط خواندن',
    desc: 'ایجنت فقط گزارش و موجودی می‌خواند و هیچ تغییری ثبت نمی‌کند.',
    badgeClass: 'bg-slate-500/15 text-slate-300 border-slate-500/30',
  },
  propose_only: {
    label: 'صف تایید انسان (پیشنهادی)',
    desc: 'همه عملیات نوشتنی ایجنت پیش‌نویس شده و با تایید شما اجرا می‌شوند.',
    badgeClass: 'bg-indigo-500/15 text-indigo-400 border-indigo-500/30',
  },
  auto_under_limit: {
    label: 'خودکار زیر سقف',
    desc: 'تراکنش‌های کوچک خودکار و مبالغ بالاتر از سقف با تایید شما اجرا می‌شوند.',
    badgeClass: 'bg-amber-500/15 text-amber-400 border-amber-500/30',
  },
  full_access: {
    label: 'دسترسی کامل',
    desc: 'ایجنت بدون توقف اجرا می‌کند (تمام عملیات در لاگ ممیزی ثبت می‌شود).',
    badgeClass: 'bg-emerald-500/15 text-emerald-400 border-emerald-500/30',
  },
};

export const PROJECT_STATUS_META: Record<string, { label: string; color: string }> = {
  lead: { label: 'مذاکره', color: '#94a3b8' },
  active: { label: 'در حال انجام', color: '#6366f1' },
  review: { label: 'بازبینی کارفرما', color: '#f59e0b' },
  completed: { label: 'تکمیل شده', color: '#10b981' },
  paused: { label: 'متوقف', color: '#f43f5e' },
};

export const INVOICE_STATUS_META: Record<string, { label: string; badge: string }> = {
  draft: { label: 'پیش‌نویس', badge: 'bg-slate-500/15 text-slate-400' },
  sent: { label: 'ارسال شده', badge: 'bg-sky-500/15 text-sky-400' },
  partial: { label: 'پرداخت جزئی', badge: 'bg-amber-500/15 text-amber-400' },
  paid: { label: 'تسویه شده', badge: 'bg-emerald-500/15 text-emerald-400' },
  overdue: { label: 'سررسید گذشته', badge: 'bg-rose-500/15 text-rose-400' },
};
