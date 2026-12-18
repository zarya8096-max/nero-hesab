import React, { useEffect, useRef, useState } from 'react';
import {
  CheckCircle2,
  Cpu,
  Database,
  Download,
  Palette,
  Plus,
  RefreshCw,
  Save,
  ShieldCheck,
  Tag,
  Trash2,
  Upload,
  User,
  Wifi,
} from 'lucide-react';
import { api, downloadFromApi } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { toLatinDigits } from '../lib/format';
import type { AiProviderConfig, AppSettings } from '../lib/types';

export const SettingsPage: React.FC = () => {
  const { settings, updateSettings, categories, aiProviders, refreshAll, pushToast } = useApp();
  const [form, setForm] = useState<AppSettings>(settings);
  const [saving, setSaving] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const restoreInputRef = useRef<HTMLInputElement>(null);

  // Custom Category creator
  const [catName, setCatName] = useState('');
  const [catKind, setCatKind] = useState<'expense' | 'income'>('expense');
  const [catColor, setCatColor] = useState('#ec4899');
  const [addingCat, setAddingCat] = useState(false);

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

  const handleRestoreFile = async (e: React.ChangeEvent<HTMLInputElement>) => {
    const file = e.target.files?.[0];
    e.target.value = '';
    if (!file) return;
    try {
      const text = await file.text();
      const parsed = JSON.parse(text);
      if (!parsed || typeof parsed !== 'object' || !Array.isArray(parsed.accounts)) {
        pushToast('فایل نامعتبر', 'این فایل یک پشتیبان معتبر نِرو حساب (JSON) نیست', 'error');
        return;
      }
      if (
        !confirm(
          `آیا مطمئنید؟ تمام داده‌های فعلی ${APP_META.nameFa} با فایل پشتیبان «${file.name}» (${parsed.accounts.length} حساب و ${(parsed.transactions ?? []).length} تراکنش) جایگزین می‌شود.`
        )
      ) {
        return;
      }
      setRestoring(true);
      const res = await api.restoreJsonBackup(parsed);
      pushToast(
        'پشتیبان با موفقیت بازیابی شد',
        `${res.accounts ?? 0} حساب و ${res.transactions ?? 0} تراکنش بازیابی شدند`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در بازیابی پشتیبان', err instanceof Error ? err.message : 'فایل JSON قابل خواندن نیست', 'error');
    } finally {
      setRestoring(false);
    }
  };

  const handleCreateCategory = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!catName.trim() || addingCat) return;
    setAddingCat(true);
    try {
      await api.createCategory({
        name: catName.trim(),
        kind: catKind,
        icon: 'tag',
        color: catColor,
      });
      pushToast('دسته‌بندی جدید ساخته شد', catName.trim(), 'success');
      setCatName('');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ساخت دسته‌بندی ناموفق بود', 'error');
    } finally {
      setAddingCat(false);
    }
  };

  return (
    <div className="animate-in space-y-6 pb-8">
      {/* 0. Standalone App Info & Personal Monthly Spending Cap */}
      <div className="surface-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-emerald-500/15 text-emerald-400">
              <ShieldCheck className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">
                اپلیکیشن مستقل {APP_META.nameFa} ({APP_META.nameEn}) — {APP_META.version}
              </h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                دیتابیس و سرور MCP اختصاصی و ۱۰۰٪ محلی روی سیستم شما (`127.0.0.1:{settings.api_port || APP_META.defaultPort}`)
              </p>
            </div>
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <button
              type="button"
              onClick={async () => {
                try {
                  await downloadFromApi('/api/v1/export/json', `${APP_META.mcpServerName}-backup.json`);
                  pushToast('پشتیبان کامل دانلود شد', `فایل ${APP_META.mcpServerName}-backup.json ذخیره شد`, 'success');
                } catch (err) {
                  pushToast('خطا در دانلود پشتیبان', err instanceof Error ? err.message : 'نامشخص', 'error');
                }
              }}
              className="btn-ghost !py-1.5 !text-xs"
            >
              <Download className="h-3.5 w-3.5 text-emerald-400" />
              دانلود پشتیبان JSON
            </button>
            <input
              ref={restoreInputRef}
              type="file"
              accept=".json,application/json"
              onChange={handleRestoreFile}
              className="hidden"
            />
            <button
              type="button"
              disabled={restoring}
              onClick={() => restoreInputRef.current?.click()}
              className="btn-ghost !py-1.5 !text-xs border-indigo-500/35 text-indigo-400"
            >
              <Upload className="h-3.5 w-3.5" />
              {restoring ? 'در حال بازیابی...' : 'بازیابی پشتیبان JSON'}
            </button>
          </div>
        </div>

        {IS_PERSONAL_APP && (
          <div className="border-t border-[var(--border-subtle)] pt-3">
            <label className="mb-1 block text-xs text-[var(--text-secondary)]">
              سقف خرج ماهانه برای محاسبه «خرج مجاز امروز» (تومان — صفر = محاسبه خودکار ۸۰٪ درآمد)
            </label>
            <div className="flex max-w-md gap-2">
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
        )}
      </div>

      {/* 1. AI & Open-Source LLM Providers */}
      <div className="surface-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <Cpu className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">مدل‌های هوش مصنوعی (موتور اختصاصی نِرو AI محلی، Ollama و BYOK API)</h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                سازگار با <b>نِرو AI محلی (127.0.0.1:4790 — Qwen3 + Qwen2.5-VL OCR با شتاب SIMD/AVX2)</b>، Ollama، LM Studio، OpenRouter، AvalAI و OpenAI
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
            {IS_PERSONAL_APP
              ? 'پروفایل شخصی شما'
              : IS_BUSINESS_APP
              ? 'مشخصات فروشگاه / کسب‌وکار (برای چاپ روی فاکتور و فیش)'
              : IS_CORPORATE_APP
              ? 'مشخصات ثبتی و حقوقی شرکت (برای چاپ روی فاکتور رسمی و گزارش فصلی)'
              : 'پروفایل فریلنسر (برای چاپ روی صورتحساب‌ها)'}
          </div>
          {(IS_BUSINESS_APP || IS_CORPORATE_APP) && (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <input
                value={form.business_name ?? ''}
                onChange={(e) => setForm({ ...form, business_name: e.target.value })}
                placeholder="نام رسمی فروشگاه / شرکت"
                className="input-field"
              />
              <input
                value={form.default_vat_percent ?? 10}
                onChange={(e) =>
                  setForm({
                    ...form,
                    default_vat_percent: Math.min(30, Math.max(0, Number(toLatinDigits(e.target.value)) || 0)),
                  })
                }
                placeholder="نرخ مالیات ارزش افزوده (٪)"
                className="input-field tnum"
                dir="ltr"
              />
              <input
                value={form.business_national_id ?? ''}
                onChange={(e) => setForm({ ...form, business_national_id: e.target.value })}
                placeholder="شناسه ملی / کد ملی"
                className="input-field tnum"
                dir="ltr"
              />
              <input
                value={form.business_economic_code ?? ''}
                onChange={(e) => setForm({ ...form, business_economic_code: e.target.value })}
                placeholder="کد اقتصادی"
                className="input-field tnum"
                dir="ltr"
              />
              <input
                value={form.business_address ?? ''}
                onChange={(e) => setForm({ ...form, business_address: e.target.value })}
                placeholder="آدرس فروشگاه روی فاکتور رسمی"
                className="input-field sm:col-span-2"
              />
            </div>
          )}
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

      {/* 2.5 Custom Categories Manager */}
      <div className="surface-card p-5 space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5">
            <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-pink-500/15 text-pink-400">
              <Tag className="h-4.5 w-4.5" />
            </div>
            <div>
              <h2 className="text-sm font-bold">مدیریت دسته‌بندی‌های دلخواه</h2>
              <p className="text-[11px] text-[var(--text-muted)]">
                دسته‌های اختصاصی هزینه و درآمد خودتان را بسازید (دسته‌های پیش‌فرض سیستم برای ایمنی دفتر قفل هستند)
              </p>
            </div>
          </div>
        </div>

        <form onSubmit={handleCreateCategory} className="flex flex-wrap items-center gap-2">
          <input
            required
            value={catName}
            onChange={(e) => setCatName(e.target.value)}
            placeholder="نام دسته جدید (مثلاً ورزش، حیوان خانگی، حق‌التالیف)"
            className="input-field !py-2 !text-xs flex-1 min-w-[200px]"
          />
          <select
            value={catKind}
            onChange={(e) => setCatKind(e.target.value as 'expense' | 'income')}
            className="input-field !w-auto !py-2 !text-xs"
          >
            <option value="expense">دسته هزینه</option>
            <option value="income">دسته درآمد</option>
          </select>
          <div className="flex items-center gap-1 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2 py-1.5">
            {['#ec4899', '#8b5cf6', '#0ea5e9', '#10b981', '#f59e0b', '#f43f5e'].map((col) => (
              <button
                key={col}
                type="button"
                onClick={() => setCatColor(col)}
                className={`h-5 w-5 rounded-full transition cursor-pointer ${
                  catColor === col ? 'ring-2 ring-white scale-110' : 'opacity-70 hover:opacity-100'
                }`}
                style={{ backgroundColor: col }}
              />
            ))}
          </div>
          <button type="submit" disabled={addingCat || !catName.trim()} className="btn-primary !py-2 !text-xs">
            <Plus className="h-4 w-4" />
            افزودن دسته
          </button>
        </form>

        <div className="flex flex-wrap gap-2">
          {categories.map((c) => (
            <div
              key={c.id}
              className="flex items-center gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-3 py-1.5 text-xs"
            >
              <span className="h-2.5 w-2.5 rounded-full shrink-0" style={{ backgroundColor: c.color }} />
              <span className="font-medium">{c.name}</span>
              <span className="text-[10px] text-[var(--text-muted)]">
                ({c.kind === 'income' ? 'درآمد' : 'هزینه'})
              </span>
              {!c.is_system && (
                <button
                  type="button"
                  title="حذف دسته‌بندی دلخواه"
                  onClick={async () => {
                    if (!confirm(`دسته‌بندی «${c.name}» حذف شود؟ تراکنش‌های این دسته حفظ می‌شوند.`)) return;
                    try {
                      await api.deleteCategory(c.id);
                      pushToast('دسته‌بندی حذف شد', c.name, 'info');
                      await refreshAll();
                    } catch (err) {
                      pushToast('خطا', err instanceof Error ? err.message : 'حذف ناموفق بود', 'error');
                    }
                  }}
                  className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                </button>
              )}
            </div>
          ))}
        </div>
      </div>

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
              const preset = IS_PERSONAL_APP
                ? 'personal_demo'
                : IS_BUSINESS_APP
                ? 'business_demo'
                : IS_CORPORATE_APP
                ? 'corporate_demo'
                : 'freelance_demo';
              if (!confirm(`تمام داده‌های فعلی با داده‌های نمونه «${APP_META.nameFa}» جایگزین شوند؟`)) return;
              try {
                await api.resetWorkspace(true, preset, APP_META.edition);
                pushToast('داده‌های نمونه بارگذاری شد', `محیط نمونه ${APP_META.nameFa} آماده شد`, 'success');
                await refreshAll();
              } catch (err) {
                pushToast('خطا', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
              }
            }}
            className="btn-ghost !text-xs"
          >
            <RefreshCw className="h-3.5 w-3.5" />
            بارگذاری دیتای نمونه {APP_META.nameFa}
          </button>
          <button
            onClick={async () => {
              if (!confirm('آیا مطمئنید؟ تمام تراکنش‌ها و داده‌های فعلی پاک شده و یک دیتابیس کاملاً خالی برای شما ساخته می‌شود.')) return;
              try {
                await api.resetWorkspace(false, 'empty', APP_META.edition);
                pushToast('دیتابیس تمیز و خالی آماده شد', 'می‌توانید حساب‌ها و اطلاعات واقعی خودتان را ثبت کنید', 'success');
                await refreshAll();
              } catch (err) {
                pushToast('خطا', err instanceof Error ? err.message : 'عملیات انجام نشد', 'error');
              }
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
