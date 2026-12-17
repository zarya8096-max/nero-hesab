import React, { useMemo, useState } from 'react';
import { Calendar, ChevronLeft, ChevronRight } from 'lucide-react';
import { fmtDigits, toLatinDigits } from '../lib/format';

const JALALI_MONTHS = [
  'فروردین', 'اردیبهشت', 'خرداد', 'تیر', 'مرداد', 'شهریور',
  'مهر', 'آبان', 'آذر', 'دی', 'بهمن', 'اسفند',
];
const WEEKDAYS = ['ش', 'ی', 'د', 'س', 'چ', 'پ', 'ج'];
const BREAKS = [-61, 9, 38, 199, 426, 686, 756, 818, 1111, 1181, 1210, 1635, 2060, 2097, 2192, 2262, 2324, 2394, 2456, 3178];

function div(a: number, b: number) {
  return Math.trunc(a / b);
}

function jalCal(jy: number) {
  const gy = jy + 621;
  let leapJ = -14;
  let jp = BREAKS[0];
  let jump = 0;
  for (let i = 1; i < BREAKS.length; i++) {
    const jm = BREAKS[i];
    jump = jm - jp;
    if (jy < jm) break;
    leapJ += div(jump, 33) * 8 + div(jump % 33, 4);
    jp = jm;
  }
  let n = jy - jp;
  leapJ += div(n, 33) * 8 + div((n % 33) + 3, 4);
  if (jump % 33 === 4 && jump - n === 4) leapJ += 1;
  const leapG = div(gy, 4) - div((div(gy, 100) + 1) * 3, 4) - 150;
  const march = 20 + leapJ - leapG;
  if (jump - n < 6) n = n - jump + div(jump + 4, 33) * 33;
  let leap = (((n + 1) % 33) - 1) % 4;
  if (leap === -1) leap = 4;
  return { leap, gy, march };
}

function g2d(gy: number, gm: number, gd: number) {
  let d = div((gy + div(gm - 8, 6) + 100100) * 1461, 4) + div(153 * ((gm + 9) % 12) + 2, 5) + gd - 34840408;
  d = d - div(div(gy + 100100 + div(gm - 8, 6), 100) * 3, 4) + 752;
  return d;
}

function j2d(jy: number, jm: number, jd: number) {
  const r = jalCal(jy);
  return g2d(r.gy, 3, r.march) + (jm - 1) * 31 - div(jm, 7) * (jm - 7) + jd - 1;
}

function d2j(jdn: number) {
  let j = 4 * jdn + 139361631;
  j = j + div(div(4 * jdn + 183187720, 146097) * 3, 4) * 4 - 3908;
  const i = div(j % 1461, 4) * 5 + 308;
  const gm = (div(i, 153) % 12) + 1;
  const gy = div(j, 1461) - 100100 + div(8 - gm, 6);
  let jy = gy - 621;
  const r = jalCal(jy);
  let k = jdn - g2d(gy, 3, r.march);
  if (k >= 0) {
    if (k <= 185) return { jy, jm: 1 + div(k, 31), jd: (k % 31) + 1 };
    k -= 186;
    return { jy, jm: 7 + div(k, 30), jd: (k % 30) + 1 };
  }
  jy -= 1;
  k += 179;
  if (r.leap === 1) k += 1;
  return { jy, jm: 7 + div(k, 30), jd: (k % 30) + 1 };
}

export function todayJalaliParts() {
  const now = new Date();
  return d2j(g2d(now.getFullYear(), now.getMonth() + 1, now.getDate()));
}

function monthDays(jy: number, jm: number) {
  if (jm <= 6) return 31;
  if (jm <= 11) return 30;
  return jalCal(jy).leap === 0 ? 30 : 29;
}

function firstWeekdayOfMonth(jy: number, jm: number) {
  // Saturday = 0 .. Friday = 6
  const jdn = j2d(jy, jm, 1);
  return (jdn + 2) % 7;
}

interface Props {
  value: string; // Jalali YYYY/MM/DD or empty
  onChange: (jalaliStr: string) => void;
  persianDigits?: boolean;
  placeholder?: string;
}

export const JalaliDatePicker: React.FC<Props> = ({
  value,
  onChange,
  persianDigits = true,
  placeholder = 'امروز (انتخاب تاریخ شمسی)',
}) => {
  const today = useMemo(() => todayJalaliParts(), []);
  const parsed = useMemo(() => {
    const clean = toLatinDigits(value || '').replace(/-/g, '/');
    const parts = clean.split('/').map(Number);
    if (parts.length === 3 && parts[0] > 1300 && parts[1] >= 1 && parts[1] <= 12 && parts[2] >= 1 && parts[2] <= 31) {
      return { jy: parts[0], jm: parts[1], jd: parts[2] };
    }
    return null;
  }, [value]);

  const [open, setOpen] = useState(false);
  const [viewYear, setViewYear] = useState(parsed?.jy ?? today.jy);
  const [viewMonth, setViewMonth] = useState(parsed?.jm ?? today.jm);

  const fmtDate = (y: number, m: number, d: number) =>
    `${String(y).padStart(4, '0')}/${String(m).padStart(2, '0')}/${String(d).padStart(2, '0')}`;

  const pickDay = (day: number) => {
    onChange(fmtDate(viewYear, viewMonth, day));
    setOpen(false);
  };

  const prevMonth = () => {
    if (viewMonth === 1) {
      setViewYear((y) => y - 1);
      setViewMonth(12);
    } else {
      setViewMonth((m) => m - 1);
    }
  };

  const nextMonth = () => {
    if (viewMonth === 12) {
      setViewYear((y) => y + 1);
      setViewMonth(1);
    } else {
      setViewMonth((m) => m + 1);
    }
  };

  const daysCount = monthDays(viewYear, viewMonth);
  const startOffset = firstWeekdayOfMonth(viewYear, viewMonth);

  return (
    <div className="relative">
      <button
        type="button"
        onClick={() => setOpen((v) => !v)}
        className="input-field flex items-center justify-between gap-2 text-right cursor-pointer"
      >
        <span className={`tnum text-xs ${value ? 'font-bold text-[var(--text-primary)]' : 'text-[var(--text-muted)]'}`}>
          {value ? fmtDigits(value, persianDigits) : placeholder}
        </span>
        <Calendar className="h-4 w-4 shrink-0 text-indigo-400" />
      </button>

      {open && (
        <div className="surface-card animate-in absolute top-full right-0 z-[70] mt-1.5 w-[276px] p-3.5 shadow-2xl">
          {/* Header */}
          <div className="mb-3 flex items-center justify-between">
            <button type="button" onClick={prevMonth} className="rounded-lg p-1.5 hover:bg-[var(--bg-surface-2)] cursor-pointer">
              <ChevronRight className="h-4 w-4" />
            </button>
            <div className="tnum text-xs font-extrabold">
              {JALALI_MONTHS[viewMonth - 1]} {fmtDigits(viewYear, persianDigits)}
            </div>
            <button type="button" onClick={nextMonth} className="rounded-lg p-1.5 hover:bg-[var(--bg-surface-2)] cursor-pointer">
              <ChevronLeft className="h-4 w-4" />
            </button>
          </div>

          {/* Weekdays */}
          <div className="mb-1.5 grid grid-cols-7 text-center text-[10px] font-bold text-[var(--text-muted)]">
            {WEEKDAYS.map((w) => (
              <div key={w} className="py-1">{w}</div>
            ))}
          </div>

          {/* Days grid */}
          <div className="grid grid-cols-7 gap-1 text-center text-xs">
            {Array.from({ length: startOffset }).map((_, i) => (
              <div key={`e_${i}`} />
            ))}
            {Array.from({ length: daysCount }, (_, i) => i + 1).map((day) => {
              const isSelected = parsed?.jy === viewYear && parsed?.jm === viewMonth && parsed?.jd === day;
              const isToday = today.jy === viewYear && today.jm === viewMonth && today.jd === day;
              return (
                <button
                  key={day}
                  type="button"
                  onClick={() => pickDay(day)}
                  className={`tnum flex h-8 w-8 items-center justify-center rounded-lg text-xs transition cursor-pointer ${
                    isSelected
                      ? 'bg-indigo-500 font-bold text-white shadow-md shadow-indigo-500/35'
                      : isToday
                        ? 'border border-indigo-400/60 font-bold text-indigo-400 hover:bg-indigo-500/15'
                        : 'hover:bg-[var(--bg-surface-2)] text-[var(--text-primary)]'
                  }`}
                >
                  {fmtDigits(day, persianDigits)}
                </button>
              );
            })}
          </div>

          {/* Quick Shortcuts */}
          <div className="mt-3 flex items-center justify-between border-t border-[var(--border-subtle)] pt-2.5 text-[11px]">
            <button
              type="button"
              onClick={() => {
                setViewYear(today.jy);
                setViewMonth(today.jm);
                onChange(fmtDate(today.jy, today.jm, today.jd));
                setOpen(false);
              }}
              className="font-bold text-indigo-400 hover:underline cursor-pointer"
            >
              امروز
            </button>
            <button
              type="button"
              onClick={() => {
                onChange('');
                setOpen(false);
              }}
              className="text-[var(--text-muted)] hover:text-[var(--text-primary)] cursor-pointer"
            >
              پاک کردن
            </button>
          </div>
        </div>
      )}
    </div>
  );
};
