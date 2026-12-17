import React, { useState } from 'react';
import { Briefcase, Check, Home, Loader2, Sparkles, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';

export const OnboardingModal: React.FC = () => {
  const { onboardingOpen, setOnboardingOpen, settings, updateSettings, refreshAll, pushToast, setPage } = useApp();
  const [busy, setBusy] = useState<string | null>(null);

  if (!onboardingOpen) return null;

  const choosePreset = async (
    key: string,
    preset: 'personal_demo' | 'freelance_demo' | 'empty',
    mode: 'personal' | 'freelance'
  ) => {
    setBusy(key);
    try {
      await api.resetWorkspace(preset !== 'empty', preset, mode);
      setOnboardingOpen(false);
      setPage('dashboard');
      await refreshAll();
      pushToast(
        mode === 'personal' ? 'نسخه شخصی نِرو حساب آماده است' : 'نسخه فریلنسری نِرو حساب آماده است',
        preset === 'empty'
          ? 'محیط کاملاً تمیز و آماده ثبت اطلاعات واقعی شماست'
          : 'داده‌های نمونه برای آشنایی سریع بارگذاری شدند',
        'success'
      );
    } catch (e) {
      pushToast('خطا در آماده‌سازی', e instanceof Error ? e.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setBusy(null);
    }
  };

  const handleSkip = async () => {
    setBusy('skip');
    try {
      await updateSettings({ ...settings, onboarding_completed: true });
      setOnboardingOpen(false);
    } finally {
      setBusy(null);
    }
  };

  return (
    <div className="fixed inset-0 z-[60] flex items-center justify-center bg-black/75 p-4 backdrop-blur-md">
      <div className="surface-card animate-in relative w-full max-w-3xl overflow-hidden border border-indigo-500/30 shadow-2xl">
        {/* Soft ambient glow */}
        <div className="pointer-events-none absolute -top-24 -left-24 h-64 w-64 rounded-full bg-emerald-500/15 blur-3xl" />
        <div className="pointer-events-none absolute -bottom-24 -right-24 h-64 w-64 rounded-full bg-indigo-500/20 blur-3xl" />

        {/* Header */}
        <div className="relative z-10 flex items-start justify-between gap-4 border-b border-[var(--border-subtle)] px-6 py-5">
          <div className="flex items-center gap-3">
            <div className="ai-gradient flex h-11 w-11 shrink-0 items-center justify-center rounded-2xl text-white shadow-lg shadow-indigo-500/30">
              <Sparkles className="h-5 w-5" />
            </div>
            <div>
              <h2 className="text-lg font-extrabold">به نِرو حساب خوش آمدید!</h2>
              <p className="mt-0.5 text-xs text-[var(--text-secondary)]">
                چطور می‌خواهید از برنامه استفاده کنید؟ محیط کار دقیقاً متناسب با سبک زندگی شما چیده می‌شود.
              </p>
            </div>
          </div>
          <button
            onClick={handleSkip}
            disabled={!!busy}
            title="بستن و ادامه با حالت فعلی"
            className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {/* Two Edition Cards */}
        <div className="relative z-10 grid grid-cols-1 gap-4 p-6 md:grid-cols-2">
          {/* Personal Edition (Recommended) */}
          <div className="flex flex-col justify-between rounded-2xl border-2 border-emerald-500/45 bg-gradient-to-b from-emerald-500/[0.09] to-[var(--bg-surface-2)]/60 p-5">
            <div>
              <div className="flex items-center justify-between gap-2">
                <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-emerald-500/20 text-emerald-400">
                  <Home className="h-5 w-5" />
                </div>
                <span className="rounded-full bg-emerald-500 px-2.5 py-1 text-[10px] font-bold text-white shadow-sm shadow-emerald-500/40">
                  پیشنهادی برای افراد عادی
                </span>
              </div>

              <h3 className="mt-4 text-base font-extrabold">نسخه شخصی و روزمره</h3>
              <p className="mt-1 text-xs leading-relaxed text-[var(--text-secondary)]">
                ساده، آرام و بدون اصطلاحات پیچیده — مخصوص مدیریت حقوق، خرج روزانه، قسط و پس‌انداز شخصی یا خانواده.
              </p>

              <ul className="mt-4 space-y-2 text-xs text-[var(--text-secondary)]">
                {[
                  'کارت «خرج مجاز امروز» (چقدر با خیال راحت خرج کنی؟)',
                  'تقویم شمسی مخارج و ثبت ۱-کلیکی کافه، سوپرمارکت و اسنپ',
                  'مدیریت حقوق، اجاره، قسط وام، قبوض و اهداف پس‌انداز',
                  'ارسال عکس رسید و پیامک بانکی با مرتب‌سازی هوش مصنوعی',
                ].map((item) => (
                  <li key={item} className="flex items-start gap-2">
                    <Check className="mt-0.5 h-3.5 w-3.5 shrink-0 text-emerald-400" />
                    <span>{item}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="mt-6 space-y-2">
              <button
                disabled={!!busy}
                onClick={() => choosePreset('p_demo', 'personal_demo', 'personal')}
                className="flex w-full items-center justify-center gap-2 rounded-xl bg-emerald-500 px-4 py-2.5 text-xs font-bold text-white shadow-lg shadow-emerald-500/25 hover:bg-emerald-400 transition cursor-pointer disabled:opacity-50"
              >
                {busy === 'p_demo' ? <Loader2 className="h-4 w-4 animate-spin" /> : <Home className="h-4 w-4" />}
                شروع نسخه شخصی (با داده‌های نمونه)
              </button>
              <button
                disabled={!!busy}
                onClick={() => choosePreset('p_empty', 'empty', 'personal')}
                className="btn-ghost w-full justify-center !py-2 !text-xs"
              >
                {busy === 'p_empty' && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                شروع با دیتابیس کاملاً خالی شخصی
              </button>
            </div>
          </div>

          {/* Freelance / Pro Edition */}
          <div className="flex flex-col justify-between rounded-2xl border border-[var(--border-strong)] bg-[var(--bg-surface-2)]/50 p-5">
            <div>
              <div className="flex items-center justify-between gap-2">
                <div className="flex h-11 w-11 items-center justify-center rounded-2xl bg-indigo-500/20 text-indigo-400">
                  <Briefcase className="h-5 w-5" />
                </div>
                <span className="rounded-full bg-indigo-500/15 px-2.5 py-1 text-[10px] font-bold text-indigo-400">
                  حرفه‌ای و پروژه‌ای
                </span>
              </div>

              <h3 className="mt-4 text-base font-extrabold">نسخه فریلنسری و کار آزاد</h3>
              <p className="mt-1 text-xs leading-relaxed text-[var(--text-secondary)]">
                تمام امکانات شخصی به‌همراه استودیو کارفرمایان، پروژه‌ها، درآمد دلاری/تتری، فاکتور رسمی و مرکز کامل ایجنت‌ها.
              </p>

              <ul className="mt-4 space-y-2 text-xs text-[var(--text-secondary)]">
                {[
                  'مدیریت کارفرمایان، پروژه‌ها و پیگیری مطالبات باز',
                  'تایمر زنده کار، نرخ ساعتی و صدور صورتحساب PDF',
                  'حساب‌های چندارزی (تومان، دلار، تتر، یورو)',
                  'مرکز کامل ایجنت‌های AI، ابزارهای MCP و REST API',
                ].map((item) => (
                  <li key={item} className="flex items-start gap-2">
                    <Check className="mt-0.5 h-3.5 w-3.5 shrink-0 text-indigo-400" />
                    <span>{item}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="mt-6 space-y-2">
              <button
                disabled={!!busy}
                onClick={() => choosePreset('f_demo', 'freelance_demo', 'freelance')}
                className="btn-primary w-full justify-center !py-2.5 !text-xs"
              >
                {busy === 'f_demo' ? <Loader2 className="h-4 w-4 animate-spin" /> : <Briefcase className="h-4 w-4" />}
                شروع نسخه فریلنسری (با داده‌های نمونه)
              </button>
              <button
                disabled={!!busy}
                onClick={() => choosePreset('f_empty', 'empty', 'freelance')}
                className="btn-ghost w-full justify-center !py-2 !text-xs"
              >
                {busy === 'f_empty' && <Loader2 className="h-3.5 w-3.5 animate-spin" />}
                شروع با دیتابیس خالی فریلنسری
              </button>
            </div>
          </div>
        </div>

        {/* Footer reassurance */}
        <div className="relative z-10 flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/40 px-6 py-3 text-[11px] text-[var(--text-muted)]">
          <span>
            هر زمان خواستید می‌توانید با یک کلیک در پایین منو بین نسخه شخصی و فریلنسری جابه‌جا شوید — اطلاعات شما هرگز پاک نمی‌شود.
          </span>
          <button
            onClick={handleSkip}
            disabled={!!busy}
            className="font-semibold text-[var(--text-secondary)] hover:text-[var(--text-primary)] underline cursor-pointer"
          >
            ادامه با وضعیت فعلی
          </button>
        </div>
      </div>
    </div>
  );
};
