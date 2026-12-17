import React, { useEffect, useState } from 'react';
import {
  Briefcase,
  CheckCircle2,
  Cpu,
  Database,
  Home,
  Palette,
  Plus,
  RefreshCw,
  Save,
  Sparkles,
  Trash2,
  User,
  Wifi,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { toLatinDigits } from '../lib/format';
import type { AiProviderConfig, AppSettings } from '../lib/types';

export const SettingsPage: React.FC = () => {
  const { settings, isPersonalMode, updateSettings, switchWorkspaceMode, setOnboardingOpen, aiProviders, refreshAll, pushToast } = useApp();
  const [form, setForm] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    setForm(settings);
  }, [settings]);

  // AI Provider editor
  const [editingProvider, setEditingProvider] = useState<Partial<AiProviderConfig> | null>(null);
  const [testResult, setTestResult] = useState<Record<string, { ok: boolean; message: string; models: string[] }>>({});
  const [testingId, setTestingId] = useState<string | null>(null);

  const saveAllSettings = async (e: React.FormEvent) => {
    e.preventDefault();
    setSaving(true);
    try {
      await updateSettings(form);
      pushToast('تنظیمات ذخیره شد', 'تغییرات با موفقیت اعمال شدند', 'success');
    } finally {
      setSaving(false);
    }
  };

  const handleSaveProvider = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!editingProvider?.name || !editingProvider.base_url || !editingProvider.model) return;
    await api.saveAiProvider({
      id: editingProvider.id,
      name: editingProvider.name,
      provider_type: editingProvider.provider_type ?? 'openai_compat',
      base_url: editingProvider.base_url,
      api_key: editingProvider.api_key ?? undefined,
      model: editingProvider.model,
      is_default: editingProvider.is_default ?? false,
      temperature: editingProvider.temperature ?? 0.2,
      max_tokens: editingProvider.max_tokens ?? 2048,
    });
    setEditingProvider(null);
    pushToast('سرویس‌دهنده هوش مصنوعی ذخیره شد', editingProvider.name, 'success');
    await refreshAll();
  };

  const runProviderTest = async (id: string) => {
    setTestingId(id);
    try {
      const res = await api.testAiProvider(id);
      setTestResult((prev) => ({ ...prev, [id]: res }));
      pushToast(res.ok ? 'اتصال موفق' : 'اتصال برقرار نشد', res.message, res.ok ? 'success' : 'error');
    } finally {
      setTestingId(null);
    }
  };

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* 0. Edition & Workspace Mode Switcher (Personal vs Freelance) */}
      <div className="surface-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400">
              <Sparkles className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">نسخه و سبک کاربری برنامه (شخصی / فریلنسری)</h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                هر زمان می‌توانید با یک کلیک بین نسخه شخصی و فریلنسری جابه‌جا شوید بدون اینکه هیچ اطلاعاتی پاک شود
              </p>
            </div>
          </div>
          <button onClick={() => setOnboardingOpen(true)} className="btn-ghost !py-1.5 !text-xs">
            نمایش راهنمای انتخاب نسخه
          </button>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          <button
            type="button"
            onClick={() => switchWorkspaceMode('personal')}
            className={`flex items-start gap-3 rounded-2xl border p-4 text-right transition cursor-pointer ${
              isPersonalMode
                ? 'border-emerald-500 bg-emerald-500/10'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 hover:border-[var(--border-strong)]'
            }`}
          >
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-emerald-500/20 text-emerald-400">
              <Home className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2 text-xs font-bold">
                <span>نسخه شخصی و روزمره</span>
                {isPersonalMode && (
                  <span className="rounded-full bg-emerald-500 px-2 py-0.5 text-[10px] text-white">فعال</span>
                )}
              </div>
              <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                داشبورد خرج مجاز امروز، تقویم مخارج شمسی، ثبت ۱-کلیکی روزمره، قسط وام و حذف منوهای پیچیده فنی.
              </p>
            </div>
          </button>

          <button
            type="button"
            onClick={() => switchWorkspaceMode('freelance')}
            className={`flex items-start gap-3 rounded-2xl border p-4 text-right transition cursor-pointer ${
              !isPersonalMode
                ? 'border-indigo-500 bg-indigo-500/10'
                : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 hover:border-[var(--border-strong)]'
            }`}
          >
            <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-indigo-500/20 text-indigo-400">
              <Briefcase className="h-5 w-5" />
            </div>
            <div>
              <div className="flex items-center gap-2 text-xs font-bold">
                <span>نسخه فریلنسری و پروژه‌ای</span>
                {!isPersonalMode && (
                  <span className="rounded-full bg-indigo-500 px-2 py-0.5 text-[10px] text-white">فعال</span>
                )}
              </div>
              <p className="mt-1 text-[11px] text-[var(--text-secondary)]">
                کارفرمایان، پروژه‌ها، تایمر زنده کار، صدور صورتحساب PDF، چندارزی و مرکز کامل ایجنت‌ها و MCP.
              </p>
            </div>
          </button>
        </div>

        <div className="grid grid-cols-1 gap-3 border-t border-[var(--border-subtle)] pt-3 md:grid-cols-2">
          <div>
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">
              سقف خرج ماهانه برای محاسبه «خرج مجاز امروز» (تومان — صفر = محاسبه خودکار)
            </label>
            <div className="flex gap-2">
              <input
                value={form.monthly_spending_goal_irt || ''}
                onChange={(e) =>
                  setForm({
                    ...form,
                    monthly_spending_goal_irt: Math.max(0, Number(toLatinDigits(e.target.value).replace(/,/g, '')) || 0),
                  })
                }
                placeholder="مثلاً 25000000 (خالی = خودکار)"
                className="input-field tnum"
                dir="ltr"
              />
              <button
                type="button"
                onClick={async () => {
                  await updateSettings(form);
                  pushToast('سقف خرج ماهانه ذخیره شد', '', 'success');
                  await refreshAll();
                }}
                className="btn-primary !px-3.5 !text-xs shrink-0"
              >
                ذخیره
              </button>
            </div>
          </div>

          <div className="flex items-center">
            <label className="flex items-center gap-2.5 text-xs cursor-pointer">
              <input
                type="checkbox"
                checked={form.show_developer_hub}
                onChange={async (e) => {
                  const next = { ...form, show_developer_hub: e.target.checked };
                  setForm(next);
                  await updateSettings(next);
                  pushToast(
                    next.show_developer_hub ? 'مرکز ایجنت و MCP در منو نمایش داده شد' : 'منو به حالت ساده شخصی درآمد',
                    '',
                    'info'
                  );
                }}
                className="accent-indigo-500"
              />
              <span>نمایش «مرکز ایجنت‌ها، MCP و API» در منوی کناری (مناسب توسعه‌دهندگان)</span>
            </label>
          </div>
        </div>
      </div>

      {/* 1. AI & Open-Source LLM Providers */}
      <div className="surface-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <Cpu className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">مدل‌های هوش مصنوعی (متن‌باز محلی و BYOK API)</h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                پشتیبانی کامل از Ollama، LM Studio، vLLM، OpenRouter، AvalAI، OpenAI، Claude و Gemini
              </p>
            </div>
          </div>
          <button
            onClick={() =>
              setEditingProvider({
                name: 'مدل سفارشی جدید',
                provider_type: 'openai_compat',
                base_url: 'http://127.0.0.1:11434/v1',
                model: 'qwen2.5:14b',
                is_default: false,
              })
            }
            className="btn-primary !py-2 !text-xs"
          >
            <Plus className="h-4 w-4" />
            افزودن مدل / API
          </button>
        </div>

        <div className="grid grid-cols-1 gap-3 lg:grid-cols-2">
          {aiProviders.map((p) => {
            const tr = testResult[p.id];
            return (
              <div key={p.id} className="surface-inset p-4 space-y-3">
                <div className="flex items-start justify-between gap-2">
                  <div>
                    <div className="flex items-center gap-2">
                      <span className="text-xs font-bold">{p.name}</span>
                      {p.is_default && (
                        <span className="rounded-full bg-indigo-500/20 px-2 py-0.5 text-[10px] font-bold text-indigo-400">
                          پیش‌فرض
                        </span>
                      )}
                    </div>
                    <div className="mt-1 font-mono text-[11px] text-[var(--text-muted)]" dir="ltr">
                      {p.model} • {p.base_url}
                    </div>
                  </div>
                  <div className="flex items-center gap-1.5">
                    <button
                      onClick={() => runProviderTest(p.id)}
                      disabled={testingId === p.id}
                      className="btn-ghost !py-1 !px-2.5 !text-[11px]"
                    >
                      <Wifi className={`h-3.5 w-3.5 ${testingId === p.id ? 'animate-pulse text-indigo-400' : ''}`} />
                      تست
                    </button>
                    <button
                      onClick={() => setEditingProvider({ ...p })}
                      className="btn-ghost !py-1 !px-2.5 !text-[11px]"
                    >
                      ویرایش
                    </button>
                    <button
                      onClick={async () => {
                        await api.deleteAiProvider(p.id);
                        await refreshAll();
                      }}
                      className="p-1.5 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {tr && (
                  <div
                    className={`rounded-xl px-3 py-2 text-[11px] ${
                      tr.ok ? 'bg-emerald-500/10 text-emerald-400' : 'bg-rose-500/10 text-rose-400'
                    }`}
                  >
                    {tr.message}
                    {tr.models.length > 0 && (
                      <div className="mt-1.5 flex flex-wrap gap-1" dir="ltr">
                        {tr.models.slice(0, 8).map((m) => (
                          <button
                            key={m}
                            onClick={async () => {
                              await api.saveAiProvider({ ...p, model: m, is_default: true });
                              pushToast('مدل انتخاب شد', m, 'success');
                              await refreshAll();
                            }}
                            className="rounded-md bg-black/25 px-2 py-0.5 font-mono text-[10px] hover:bg-indigo-500 hover:text-white cursor-pointer"
                          >
                            {m}
                          </button>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
            );
          })}
        </div>

        {/* Inline Provider Editor */}
        {editingProvider && (
          <form onSubmit={handleSaveProvider} className="rounded-2xl border border-indigo-500/30 bg-indigo-500/[0.05] p-4 space-y-3">
            <div className="text-xs font-bold text-indigo-400">پیکربندی سرویس‌دهنده هوش مصنوعی</div>
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <input
                required
                value={editingProvider.name ?? ''}
                onChange={(e) => setEditingProvider({ ...editingProvider, name: e.target.value })}
                placeholder="نام نمایشی (مثلاً Ollama Qwen)"
                className="input-field"
              />
              <select
                value={editingProvider.provider_type ?? 'openai_compat'}
                onChange={(e) => setEditingProvider({ ...editingProvider, provider_type: e.target.value as AiProviderConfig['provider_type'] })}
                className="input-field"
              >
                <option value="ollama">Ollama محلی (متن‌باز رایگان)</option>
                <option value="lm_studio">LM Studio محلی</option>
                <option value="openrouter">OpenRouter</option>
                <option value="openai_compat">OpenAI-Compatible (AvalAI / vLLM / DeepSeek)</option>
                <option value="anthropic">Anthropic Claude</option>
                <option value="gemini">Google Gemini</option>
              </select>
              <input
                required
                value={editingProvider.base_url ?? ''}
                onChange={(e) => setEditingProvider({ ...editingProvider, base_url: e.target.value })}
                placeholder="Base URL (مثلاً http://127.0.0.1:11434/v1)"
                className="input-field font-mono text-xs"
                dir="ltr"
              />
              <input
                required
                value={editingProvider.model ?? ''}
                onChange={(e) => setEditingProvider({ ...editingProvider, model: e.target.value })}
                placeholder="نام مدل (مثلاً qwen2.5:7b یا deepseek/deepseek-chat)"
                className="input-field font-mono text-xs"
                dir="ltr"
              />
              <input
                type="password"
                value={editingProvider.api_key ?? ''}
                onChange={(e) => setEditingProvider({ ...editingProvider, api_key: e.target.value })}
                placeholder="API Key (برای Ollama محلی خالی بگذارید)"
                className="input-field font-mono text-xs"
                dir="ltr"
              />
              <label className="flex items-center gap-2 text-xs cursor-pointer">
                <input
                  type="checkbox"
                  checked={!!editingProvider.is_default}
                  onChange={(e) => setEditingProvider({ ...editingProvider, is_default: e.target.checked })}
                  className="accent-indigo-500"
                />
                انتخاب به‌عنوان مدل پیش‌فرض دستیار نِرو
              </label>
            </div>
            <div className="flex justify-end gap-2">
              <button type="button" onClick={() => setEditingProvider(null)} className="btn-ghost !text-xs">انصراف</button>
              <button type="submit" className="btn-primary !text-xs">ذخیره سرویس‌دهنده</button>
            </div>
          </form>
        )}
      </div>

      {/* 2. Appearance + Freelancer Profile */}
      <form onSubmit={saveAllSettings} className="grid grid-cols-1 gap-5 lg:grid-cols-2">
        <div className="surface-card p-5 space-y-4">
          <div className="flex items-center gap-2 text-sm font-bold">
            <Palette className="h-4.5 w-4.5 text-indigo-400" />
            ظاهر، زبان و نمایش اعداد
          </div>
          <div className="space-y-3">
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">تم برنامه</label>
              <select
                value={form.theme}
                onChange={(e) => setForm({ ...form, theme: e.target.value as AppSettings['theme'] })}
                className="input-field"
              >
                <option value="dark">تیره مدرن (Obsidian Dark)</option>
                <option value="light">روشن مینیمال (Warm Alabaster)</option>
                <option value="system">هماهنگ با ویندوز (System)</option>
              </select>
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">واحد نمایش مبالغ ایرانی</label>
              <select
                value={form.currency_display}
                onChange={(e) => setForm({ ...form, currency_display: e.target.value as 'IRT' | 'IRR' })}
                className="input-field"
              >
                <option value="IRT">تومان (پیشنهادی)</option>
                <option value="IRR">ریال</option>
              </select>
            </div>
            <label className="flex items-center gap-2.5 text-xs cursor-pointer pt-1">
              <input
                type="checkbox"
                checked={form.persian_digits}
                onChange={(e) => setForm({ ...form, persian_digits: e.target.checked })}
                className="accent-indigo-500"
              />
              نمایش ارقام به صورت فارسی (۱۲۳٬۴۵۶)
            </label>
          </div>
        </div>

        <div className="surface-card p-5 space-y-4">
          <div className="flex items-center gap-2 text-sm font-bold">
            <User className="h-4.5 w-4.5 text-emerald-400" />
            {isPersonalMode ? 'پروفایل شخصی شما' : 'پروفایل فریلنسر (برای چاپ روی صورتحساب‌ها)'}
          </div>
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
            <input
              value={form.freelancer_name}
              onChange={(e) => setForm({ ...form, freelancer_name: e.target.value })}
              placeholder="نام و نام خانوادگی"
              className="input-field"
            />
            <input
              value={form.freelancer_title}
              onChange={(e) => setForm({ ...form, freelancer_title: e.target.value })}
              placeholder="عنوان شغلی"
              className="input-field"
            />
            <input
              value={form.freelancer_phone}
              onChange={(e) => setForm({ ...form, freelancer_phone: e.target.value })}
              placeholder="تلفن تماس"
              className="input-field"
              dir="ltr"
            />
            <input
              value={form.freelancer_email}
              onChange={(e) => setForm({ ...form, freelancer_email: e.target.value })}
              placeholder="ایمیل"
              className="input-field"
              dir="ltr"
            />
          </div>
          <input
            value={form.default_payment_info}
            onChange={(e) => setForm({ ...form, default_payment_info: e.target.value })}
            placeholder="اطلاعات کارت / شبا پیش‌فرض در پایین فاکتورها"
            className="input-field"
          />
          <div className="flex justify-end">
            <button type="submit" disabled={saving} className="btn-primary !text-xs">
              <Save className="h-4 w-4" />
              {saving ? 'در حال ذخیره...' : 'ذخیره تنظیمات'}
            </button>
          </div>
        </div>
      </form>

      {/* 3. Workspace Data Reset / Demo Data */}
      <div className="surface-card p-5 flex flex-wrap items-center justify-between gap-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
            <Database className="h-5 w-5" />
          </div>
          <div>
            <h3 className="text-sm font-bold">مدیریت داده‌ها و شروع کار شخصی</h3>
            <p className="text-xs text-[var(--text-muted)]">
              می‌توانید داده‌های نمونه را پاک کرده و با دیتابیس تمیز شخصی خودتان شروع کنید، یا دوباره دیتای دمو را بارگذاری کنید.
            </p>
          </div>
        </div>
        <div className="flex flex-wrap gap-2">
          <button
            onClick={async () => {
              if (!confirm('تمام داده‌های فعلی با داده‌های نمونه «نسخه شخصی» (حقوق، سوپرمارکت، اجاره، قسط وام و اهداف) جایگزین شوند؟')) return;
              await api.resetWorkspace(true, 'personal_demo', 'personal');
              pushToast('دیتای نمونه شخصی بارگذاری شد', 'نسخه شخصی با حساب‌ها و اقساط نمونه آماده شد', 'success');
              await refreshAll();
            }}
            className="flex items-center gap-1.5 rounded-xl border border-emerald-500/35 bg-emerald-500/10 px-3.5 py-2 text-xs font-bold text-emerald-400 hover:bg-emerald-500/20 cursor-pointer"
          >
            <Home className="h-3.5 w-3.5" />
            دیتای نمونه شخصی
          </button>
          <button
            onClick={async () => {
              if (!confirm('تمام داده‌های فعلی با دیتای نمونه فریلنسری جایگزین شوند؟')) return;
              await api.resetWorkspace(true, 'freelance_demo', 'freelance');
              pushToast('داده‌های نمونه فریلنسری بارگذاری شد', 'حساب‌ها و پروژه‌های نمونه آماده شدند', 'success');
              await refreshAll();
            }}
            className="btn-ghost !text-xs"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            دیتای نمونه فریلنسری
          </button>
          <button
            onClick={async () => {
              if (!confirm('آیا مطمئنید؟ تمام تراکنش‌ها و داده‌های فعلی پاک شده و یک محیط کاملاً خالی برای شما ساخته می‌شود.')) return;
              await api.resetWorkspace(false, 'empty', settings.workspace_mode);
              pushToast('محیط شخصی خالی آماده شد', 'می‌توانید حساب‌ها و تراکنش‌های واقعی خودتان را ثبت کنید', 'success');
              await refreshAll();
            }}
            className="flex items-center gap-1.5 rounded-xl border border-rose-500/35 bg-rose-500/10 px-3.5 py-2 text-xs font-bold text-rose-400 hover:bg-rose-500/20 cursor-pointer"
          >
            <CheckCircle2 className="h-3.5 w-3.5" />
            شروع با دیتابیس تمیز و خالی
          </button>
        </div>
      </div>
    </div>
  );
};
