import React, { useRef, useState } from 'react';
import { Bot, CheckCircle2, Maximize2, Send, Sparkles, Wrench, X } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META } from '../lib/edition';
import type { ChatMessage } from '../lib/types';

const FREELANCE_PROMPTS = [
  'خلاصه وضعیت مالی این ماهم چطوره؟',
  'وضعیت بودجه‌های این ماه رو بگو',
  'پروژه‌ها و فاکتورهای بازم چیه؟',
  '۳۲۰ هزار تومن ناهار از بلوبانک',
];

const PERSONAL_PROMPTS = [
  'امروز چقدر می‌تونم با خیال راحت خرج کنم؟',
  'ترازنامه و ممیزی سلامت دفترم چطوره؟',
  'وضعیت بودجه و قسط‌های این ماه رو بگو',
  '۲۵۰ هزار تومن سوپرمارکت از بلوبانک',
];

const BUSINESS_PROMPTS = [
  'فروش امروز، سود خالص و کم‌موجودی انبار چطوره؟',
  'تراز آزمایشی دوطرفه و سلامت دفتر رو بررسی کن',
  'وضعیت چک‌های صیادی و طلب مشتریان چیه؟',
  '۴۵۰ هزار تومن هزینه پیک از صندوق نقدی فروشگاه',
];

const CORPORATE_PROMPTS = [
  'گزارش جامع مدیر مالی (حقوق، مراکز هزینه، تنخواه و سود خالص) بده',
  'وضعیت بودجه مراکز هزینه و اسناد تنخواه منتظر تایید چطوره؟',
  'تراز آزمایشی دوطرفه، ترازنامه و ممیزی سلامت دفتر شرکت رو بررسی کن',
  'گزارش فصلی مالیات ارزش افزوده و بیمه پرسنل چقدره؟',
];

export const AiSideDrawer: React.FC = () => {
  const { aiDrawerOpen, setAiDrawerOpen, aiProviders, isPersonalMode, isBusinessMode, isCorporateMode, setPage, refreshAll } = useApp();
  const QUICK_PROMPTS = isPersonalMode
    ? PERSONAL_PROMPTS
    : isBusinessMode
    ? BUSINESS_PROMPTS
    : isCorporateMode
    ? CORPORATE_PROMPTS
    : FREELANCE_PROMPTS;
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      id: 'welcome',
      role: 'assistant',
      content: `سلام! من دستیار هوشمند ${APP_META.nameFa} هستم. به‌صورت ۱۰۰٪ محلی به دیتابیس حسابداری و ابزارهای MCP شما دسترسی دارم. می‌توانید از من تحلیل مالی بخواهید یا به فارسی ساده تراکنش ثبت کنید.`,
      provider_name: `دستیار ${APP_META.nameFa}`,
      timestamp: new Date().toISOString(),
    },
  ]);
  const [input, setInput] = useState('');
  const [providerId, setProviderId] = useState<string>('');
  const [sending, setSending] = useState(false);
  const bottomRef = useRef<HTMLDivElement>(null);

  if (!aiDrawerOpen) return null;

  const sendMessage = async (textOverride?: string) => {
    const content = (textOverride ?? input).trim();
    if (!content || sending) return;
    const userMsg: ChatMessage = {
      id: `u_${Date.now()}`,
      role: 'user',
      content,
      timestamp: new Date().toISOString(),
    };
    const nextHistory = [...messages, userMsg];
    setMessages(nextHistory);
    setInput('');
    setSending(true);
    setTimeout(() => bottomRef.current?.scrollIntoView({ behavior: 'smooth' }), 50);

    try {
      const resp = await api.aiChat({
        messages: nextHistory
          .filter((m) => m.id !== 'welcome')
          .map((m) => ({ role: m.role, content: m.content })),
        provider_id: providerId || undefined,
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
      await refreshAll();
    } catch (err) {
      setMessages((prev) => [
        ...prev,
        {
          id: `e_${Date.now()}`,
          role: 'assistant',
          content: `خطا در ارتباط با دستیار: ${err instanceof Error ? err.message : 'نامشخص'}`,
          timestamp: new Date().toISOString(),
        },
      ]);
    } finally {
      setSending(false);
      setTimeout(() => bottomRef.current?.scrollIntoView({ behavior: 'smooth' }), 80);
    }
  };

  return (
    <div className="no-print fixed inset-y-0 left-0 z-40 flex w-full max-w-[410px] flex-col border-r border-[var(--border-strong)] bg-[var(--bg-sidebar)] shadow-2xl">
      {/* Header */}
      <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-4 py-3.5">
        <div className="flex items-center gap-2.5">
          <div className="ai-gradient flex h-8 w-8 items-center justify-center rounded-xl text-white">
            <Sparkles className="h-4 w-4" />
          </div>
          <div>
            <div className="text-sm font-bold">دستیار هوشمند {APP_META.nameFa}</div>
            <div className="text-[11px] text-[var(--text-muted)]">متصل به ابزارهای محلی MCP</div>
          </div>
        </div>
        <div className="flex items-center gap-1">
          <button
            onClick={() => {
              setAiDrawerOpen(false);
              setPage('copilot');
            }}
            title="نمای تمام‌صفحه"
            className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <Maximize2 className="h-4 w-4" />
          </button>
          <button
            onClick={() => setAiDrawerOpen(false)}
            className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-surface-2)] hover:text-[var(--text-primary)] cursor-pointer"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* Model Selector */}
      <div className="border-b border-[var(--border-subtle)] px-4 py-2.5">
        <select
          value={providerId}
          onChange={(e) => setProviderId(e.target.value)}
          className="input-field !py-1.5 !text-xs"
        >
          <option value="">مدل پیش‌فرض (Ollama محلی / آفلاین هوشمند)</option>
          {aiProviders.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name} — {p.model}
            </option>
          ))}
        </select>
      </div>

      {/* Messages */}
      <div className="flex-1 space-y-3 overflow-y-auto p-4">
        {messages.map((m) => (
          <div key={m.id} className={`flex flex-col ${m.role === 'user' ? 'items-start' : 'items-end'}`}>
            <div
              className={`max-w-[92%] rounded-2xl px-3.5 py-2.5 text-xs leading-6 whitespace-pre-wrap ${
                m.role === 'user'
                  ? 'bg-indigo-600 text-white rounded-tr-sm'
                  : 'surface-inset text-[var(--text-primary)] rounded-tl-sm'
              }`}
            >
              {m.tool_traces && m.tool_traces.length > 0 && (
                <div className="mb-2 flex flex-wrap gap-1.5 border-b border-[var(--border-subtle)] pb-2">
                  {m.tool_traces.map((t, idx) => (
                    <span
                      key={idx}
                      className="inline-flex items-center gap-1 rounded-md bg-indigo-500/15 px-2 py-0.5 font-mono text-[10px] text-indigo-300"
                      dir="ltr"
                    >
                      <Wrench className="h-2.5 w-2.5" />
                      {t.tool_name}
                      {t.success && <CheckCircle2 className="h-2.5 w-2.5 text-emerald-400" />}
                    </span>
                  ))}
                </div>
              )}
              {m.content}
            </div>
            {m.role === 'assistant' && m.provider_name && (
              <span className="mt-1 flex items-center gap-1 text-[10px] text-[var(--text-muted)]">
                <Bot className="h-3 w-3" /> {m.provider_name}
                {m.model ? ` (${m.model})` : ''}
              </span>
            )}
          </div>
        ))}
        {sending && (
          <div className="flex items-center gap-2 text-xs text-indigo-400">
            <Sparkles className="h-3.5 w-3.5 animate-spin" />
            در حال بررسی دفتر حسابداری و اجرای ابزارها...
          </div>
        )}
        <div ref={bottomRef} />
      </div>

      {/* Quick Prompts */}
      <div className="flex gap-1.5 overflow-x-auto border-t border-[var(--border-subtle)] px-3 py-2">
        {QUICK_PROMPTS.map((qp) => (
          <button
            key={qp}
            onClick={() => sendMessage(qp)}
            className="shrink-0 rounded-full border border-[var(--border-subtle)] bg-[var(--bg-surface-2)] px-2.5 py-1 text-[11px] text-[var(--text-secondary)] hover:border-indigo-500/40 hover:text-[var(--text-primary)] cursor-pointer"
          >
            {qp}
          </button>
        ))}
      </div>

      {/* Input */}
      <form
        onSubmit={(e) => {
          e.preventDefault();
          sendMessage();
        }}
        className="flex items-center gap-2 border-t border-[var(--border-subtle)] p-3"
      >
        <input
          value={input}
          onChange={(e) => setInput(e.target.value)}
          placeholder="سوال بپرسید یا تراکنش فارسی بنویسید..."
          className="input-field !py-2.5 !text-xs"
        />
        <button type="submit" disabled={sending || !input.trim()} className="btn-primary !p-2.5">
          <Send className="h-4 w-4" />
        </button>
      </form>
    </div>
  );
};
