import React, { useEffect, useRef, useState } from 'react';
import {
  Bot,
  CheckCircle2,
  Cpu,
  MessageSquare,
  Plus,
  Send,
  Settings,
  ShieldAlert,
  Sparkles,
  Trash2,
  Wrench,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from '../lib/edition';
import type { AiThread, ChatMessage } from '../lib/types';

const FREELANCE_TEMPLATES = [
  {
    title: 'امتیاز سلامت مالی و تحلیل ماه',
    prompt: 'با ابزار get_financial_insights امتیاز سلامت مالی، هشدارهای مهم و پیشنهادهای دقیق بهبود وضعیت مالی این ماه من رو بگو.',
  },
  {
    title: 'شبیه‌سازی ۶ ماه آینده',
    prompt: 'با ابزار simulate_cashflow_forecast پیش‌بینی کن اگر ماهی ۱۰ میلیون درآمد فریلنسری بیشتر داشته باشم دارایی من در ۶ ماه آینده چقدر میشه؟',
  },
  {
    title: 'پیگیری فاکتورهای باز فریلنسری',
    prompt: 'پروژه‌های فعال و فاکتورهای پرداخت‌نشده من کدام‌ها هستند؟ برای هر کارفرمای دارای مانده یک پیام پیگیری محترمانه بنویس.',
  },
  {
    title: 'ثبت سریع با هوش مصنوعی',
    prompt: '۴۸۰ هزار تومن خرید کتاب و قهوه از کارت بلوبانک ثبت کن',
  },
];

const PERSONAL_TEMPLATES = [
  {
    title: 'امروز چقدر با خیال راحت خرج کنم؟',
    prompt: 'با ابزار get_personal_daily_summary بگو امروز چقدر می‌تونم با خیال راحت خرج کنم، اقساط پیش‌رو چیا هستن و وضعیت بودجه‌م چطوره؟',
  },
  {
    title: 'پولم این ماه کجا رفت؟',
    prompt: 'مخارج این ماه من رو دسته‌بندی کن، بگو بیشترین خرجم در چه بخش‌هایی بوده و ۳ راهکار ساده برای صرفه‌جویی پیشنهاد بده.',
  },
  {
    title: 'شبیه‌سازی پس‌انداز ۶ ماه آینده',
    prompt: 'با ابزار simulate_cashflow_forecast حساب کن اگر ۱۵ درصد از هزینه‌های ماهانه‌ام رو کم کنم، ۶ ماه دیگه چقدر پس‌انداز خواهم داشت؟',
  },
  {
    title: 'ثبت سریع خرج روزمره',
    prompt: '۳۲۰ هزار تومن خرید سوپرمارکت از کارت بلوبانک ثبت کن',
  },
];

const BUSINESS_TEMPLATES = [
  {
    title: 'گزارش فروش امروز، سود خالص و انبار',
    prompt: 'با ابزار get_business_summary فروش امروز، سود ناخالص و خالص ماه جاری، کالاهای کم‌موجودی و مطالبات مشتریان را تحلیل کن.',
  },
  {
    title: 'بررسی تراز آزمایشی دوطرفه و سلامت دفتر',
    prompt: 'با ابزارهای get_trial_balance و get_ledger_integrity بررسی کن آیا کل دفتر روزنامه تراز است و وضعیت ارزش افزوده چطور است.',
  },
  {
    title: 'چک‌های صیادی تجاری و نقدینگی',
    prompt: 'وضعیت چک‌های صیادی پرداختی و دریافتی فروشگاه و بدهی به تأمین‌کنندگان چطور است؟',
  },
  {
    title: 'ثبت سریع هزینه جاری مغازه',
    prompt: '۱ میلیون و ۲۰۰ هزار تومن هزینه پیک و بسته‌بندی از صندوق نقدی فروشگاه ثبت کن',
  },
];

const CORPORATE_TEMPLATES = [
  {
    title: 'گزارش هیئت‌مدیره (CFO Briefing)',
    prompt: 'با ابزار get_corporate_summary و get_cost_center_report وضعیت خزانه، سود خالص، هزینه پرسنل، انحراف بودجه مراکز هزینه و تنخواه‌های باز را تحلیل کن.',
  },
  {
    title: 'کنترل تراز آزمایشی، ترازنامه و ممیزی دفتر',
    prompt: 'با ابزارهای get_trial_balance، get_balance_sheet و get_ledger_integrity سلامت کل دفترکل شرکت را بررسی و گزارش کن.',
  },
  {
    title: 'گزارش معاملات فصلی (ماده ۱۶۹) و مالیات',
    prompt: 'با ابزار get_quarterly_tax_report جمع فروش مشمول، مالیات ارزش افزوده پرداختنی، مالیات حقوق و جمع بیمه تامین اجتماعی دوره را گزارش بده.',
  },
  {
    title: 'بررسی اموال و استهلاک ماهانه',
    prompt: 'با ابزار list_fixed_assets فهرست دارایی‌های ثابت، ارزش دفتری و استهلاک ماهانه شرکت را خلاصه کن.',
  },
];

const WELCOME_MSG: ChatMessage = {
  id: 'intro',
  role: 'assistant',
  content: `خوش آمدید به دستیار هوشمند ${APP_META.nameFa} ${APP_META.version} ✨\n\nتمام گفتگوها، اسناد حسابداری دوطرفه و داده‌های شما ۱۰۰٪ محلی روی سیستم خودتان در دیتابیس SQLite ذخیره می‌شوند. علاوه بر کار مستقل، هر زمان بخواهید می‌توانید ایجنت خارجی خود را از طریق MCP محلی به همین برنامه وصل کنید.`,
  provider_name: `دستیار ${APP_META.nameFa}`,
  timestamp: new Date().toISOString(),
};

export const AiCopilotPage: React.FC = () => {
  const { aiProviders, isPersonalMode, isBusinessMode, isCorporateMode, setPage, refreshAll } = useApp();
  const TEMPLATES = isPersonalMode
    ? PERSONAL_TEMPLATES
    : isBusinessMode
    ? BUSINESS_TEMPLATES
    : isCorporateMode
    ? CORPORATE_TEMPLATES
    : FREELANCE_TEMPLATES;
  const [threads, setThreads] = useState<AiThread[]>([]);
  const [activeThreadId, setActiveThreadId] = useState<string | null>(null);
  const [providerId, setProviderId] = useState('');
  const [autoExecute, setAutoExecute] = useState(false);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [messages, setMessages] = useState<ChatMessage[]>([WELCOME_MSG]);
  const endRef = useRef<HTMLDivElement>(null);

  const loadThreads = async () => {
    const list = await api.listAiThreads();
    setThreads(list);
    return list;
  };

  useEffect(() => {
    loadThreads()
      .then((list) => {
        if (list.length > 0 && !activeThreadId) {
          selectThread(list[0].id);
        }
      })
      .catch(() => {});
  }, []);

  const selectThread = async (id: string) => {
    setActiveThreadId(id);
    try {
      const stored = await api.getAiThreadMessages(id);
      if (stored.length === 0) {
        setMessages([WELCOME_MSG]);
      } else {
        setMessages(
          stored.map((m) => ({
            id: m.id,
            role: m.role,
            content: m.content,
            model: m.model ?? undefined,
            provider_name: m.provider_name ?? undefined,
            used_fallback: m.used_fallback,
            tool_traces: m.tool_traces,
            timestamp: m.created_at,
          }))
        );
      }
    } catch {
      setMessages([WELCOME_MSG]);
    }
  };

  const startNewThread = async () => {
    const created = await api.createAiThread('گفتگوی مالی جدید', providerId || undefined);
    setThreads((prev) => [created, ...prev]);
    setActiveThreadId(created.id);
    setMessages([WELCOME_MSG]);
  };

  const send = async (override?: string) => {
    const text = (override ?? input).trim();
    if (!text || sending) return;

    let tid = activeThreadId;
    if (!tid) {
      const created = await api.createAiThread(text.slice(0, 42), providerId || undefined);
      tid = created.id;
      setActiveThreadId(tid);
      setThreads((prev) => [created, ...prev]);
    }

    const uMsg: ChatMessage = {
      id: `u_${Date.now()}`,
      role: 'user',
      content: text,
      timestamp: new Date().toISOString(),
    };
    const next = [...messages.filter((m) => m.id !== 'intro'), uMsg];
    setMessages(next);
    setInput('');
    setSending(true);
    setTimeout(() => endRef.current?.scrollIntoView({ behavior: 'smooth' }), 40);

    try {
      const resp = await api.aiChat({
        messages: next.map((m) => ({ role: m.role, content: m.content })),
        provider_id: providerId || undefined,
        thread_id: tid,
        auto_execute: autoExecute,
      });
      setMessages((prev) => [
        ...prev,
        {
          id: `a_${Date.now()}`,
          role: 'assistant',
          content: resp.reply,
          model: resp.model,
          provider_name: resp.provider_name,
          used_fallback: resp.used_fallback,
          tool_traces: resp.tool_traces,
          timestamp: new Date().toISOString(),
        },
      ]);
      await Promise.all([loadThreads(), refreshAll()]);
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        {
          id: `e_${Date.now()}`,
          role: 'assistant',
          content: `خطا: ${err instanceof Error ? err.message : 'پاسخ دریافت نشد'}`,
          timestamp: new Date().toISOString(),
        },
      ]);
    } finally {
      setSending(false);
      setTimeout(() => endRef.current?.scrollIntoView({ behavior: 'smooth' }), 60);
    }
  };

  return (
    <div className="animate-in grid h-[calc(100vh-110px)] grid-cols-1 gap-4 lg:grid-cols-12">
      {/* Main Chat Column */}
      <div className="surface-card flex flex-col overflow-hidden lg:col-span-8 xl:col-span-9">
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <Sparkles className="h-4.5 w-4.5" />
            </div>
            <div>
              <div className="text-sm font-bold">استودیوی دستیار هوشمند {APP_META.nameFa} (حافظه دائمی)</div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Function Calling روی{' '}
                {IS_PERSONAL_APP
                  ? '۳۷ ابزار محلی شخصی، ترازنامه و جریان نقد'
                  : IS_BUSINESS_APP
                  ? '۴۵ ابزار محلی فروشگاه، انبار، POS و دفتر کل'
                  : IS_CORPORATE_APP
                  ? '۵۶ ابزار محلی شرکتی (حقوق، مراکز هزینه، اموال، تنخواه و فصلی)'
                  : '۴۸ ابزار محلی فریلنسری و دفتر دوطرفه'}
              </div>
            </div>
          </div>
          <div className="flex items-center gap-2">
            <select
              value={providerId}
              onChange={(e) => setProviderId(e.target.value)}
              className="input-field !w-auto !py-1.5 !text-xs"
            >
              <option value="">مدل پیش‌فرض (Ollama / آفلاین)</option>
              {aiProviders.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name} ({p.model})
                </option>
              ))}
            </select>
            <button onClick={() => setPage('settings')} className="btn-ghost !py-1.5 !text-xs">
              <Settings className="h-3.5 w-3.5" />
              مدل‌ها
            </button>
          </div>
        </div>

        <div className="flex-1 space-y-4 overflow-y-auto p-5">
          {messages.map((m) => (
            <div key={m.id} className={`flex flex-col ${m.role === 'user' ? 'items-start' : 'items-end'}`}>
              <div
                className={`max-w-[85%] rounded-2xl px-4 py-3 text-xs leading-6 whitespace-pre-wrap ${
                  m.role === 'user'
                    ? 'bg-indigo-600 text-white rounded-tr-sm shadow-lg shadow-indigo-500/20'
                    : 'surface-inset text-[var(--text-primary)] rounded-tl-sm'
                }`}
              >
                {m.tool_traces && m.tool_traces.length > 0 && (
                  <div className="mb-3 space-y-1.5 border-b border-[var(--border-subtle)] pb-2.5">
                    <div className="text-[10px] font-bold text-indigo-400">ابزارهای اجرا شده:</div>
                    <div className="flex flex-wrap gap-1.5">
                      {m.tool_traces.map((tr, i) => (
                        <span
                          key={i}
                          className="inline-flex items-center gap-1.5 rounded-lg bg-indigo-500/15 px-2.5 py-1 font-mono text-[10px] text-indigo-300"
                          dir="ltr"
                        >
                          <Wrench className="h-3 w-3" />
                          {tr.tool_name}
                          {tr.success && <CheckCircle2 className="h-3 w-3 text-emerald-400" />}
                        </span>
                      ))}
                    </div>
                  </div>
                )}
                {m.content}
              </div>
              {m.role === 'assistant' && m.provider_name && (
                <div className="mt-1 flex items-center gap-1.5 text-[10px] text-[var(--text-muted)]">
                  <Bot className="h-3 w-3 text-indigo-400" />
                  <span>{m.provider_name}</span>
                  {m.model && <span className="font-mono" dir="ltr">• {m.model}</span>}
                </div>
              )}
            </div>
          ))}
          {sending && (
            <div className="flex items-center gap-2 text-xs text-indigo-400">
              <Cpu className="h-4 w-4 animate-spin" />
              در حال تحلیل درخواست و اجرای ابزارهای مالی...
            </div>
          )}
          <div ref={endRef} />
        </div>

        <form
          onSubmit={(e) => {
            e.preventDefault();
            send();
          }}
          className="flex items-center gap-2.5 border-t border-[var(--border-subtle)] p-4"
        >
          <input
            value={input}
            onChange={(e) => setInput(e.target.value)}
            placeholder="سوال تحلیلی بپرسید، پیش‌بینی بخواهید یا تراکنش فارسی ثبت کنید..."
            className="input-field !py-3"
          />
          <button type="submit" disabled={sending || !input.trim()} className="btn-primary !px-5 !py-3">
            <Send className="h-4 w-4" />
            ارسال
          </button>
        </form>
      </div>

      {/* Right Sidebar: Persistent Threads + Safety + Quick Templates */}
      <div className="flex flex-col gap-4 lg:col-span-4 xl:col-span-3 overflow-y-auto">
        <div className="surface-card p-4 space-y-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-bold">تاریخچه گفتگوها</span>
            <button onClick={startNewThread} className="flex items-center gap-1 rounded-lg bg-indigo-500/15 px-2.5 py-1 text-[11px] font-bold text-indigo-400 hover:bg-indigo-500/25 cursor-pointer">
              <Plus className="h-3.5 w-3.5" />
              گفتگوی جدید
            </button>
          </div>
          <div className="max-h-44 space-y-1.5 overflow-y-auto">
            {threads.length === 0 ? (
              <div className="py-4 text-center text-[11px] text-[var(--text-muted)]">اولین پیام شما به‌طور خودکار ذخیره می‌شود</div>
            ) : (
              threads.map((t) => (
                <div
                  key={t.id}
                  onClick={() => selectThread(t.id)}
                  className={`group flex cursor-pointer items-center justify-between gap-2 rounded-xl px-3 py-2 text-xs transition ${
                    activeThreadId === t.id
                      ? 'bg-indigo-500/15 text-indigo-300 font-semibold border border-indigo-500/30'
                      : 'hover:bg-[var(--bg-surface-2)] text-[var(--text-secondary)]'
                  }`}
                >
                  <div className="flex items-center gap-2 min-w-0">
                    <MessageSquare className="h-3.5 w-3.5 shrink-0 text-indigo-400" />
                    <span className="truncate">{t.title}</span>
                  </div>
                  <button
                    onClick={async (e) => {
                      e.stopPropagation();
                      await api.deleteAiThread(t.id);
                      if (activeThreadId === t.id) {
                        setActiveThreadId(null);
                        setMessages([WELCOME_MSG]);
                      }
                      await loadThreads();
                    }}
                    className="opacity-0 group-hover:opacity-100 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>

        <div className="surface-card p-4 space-y-2.5">
          <div className="flex items-center gap-2 text-xs font-bold">
            <ShieldAlert className="h-4 w-4 text-amber-400" />
            سیاست ایمنی دستیار
          </div>
          <label className="flex cursor-pointer items-start gap-2.5 text-xs text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={autoExecute}
              onChange={(e) => setAutoExecute(e.target.checked)}
              className="mt-0.5 accent-indigo-500"
            />
            <span>اجرای خودکار تراکنش‌های زیر سقف (بدون رفتن به صف تایید)</span>
          </label>
        </div>

        <div className="surface-card p-4 space-y-2">
          <div className="text-xs font-bold">پیشنهادهای تحلیلی</div>
          {TEMPLATES.map((t) => (
            <button
              key={t.title}
              onClick={() => send(t.prompt)}
              className="surface-inset w-full p-2.5 text-right transition hover:border-indigo-500/40 cursor-pointer"
            >
              <div className="text-xs font-bold text-indigo-400">{t.title}</div>
              <div className="mt-0.5 line-clamp-2 text-[11px] text-[var(--text-secondary)]">{t.prompt}</div>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
