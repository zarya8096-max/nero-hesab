import React, { useRef, useState } from 'react';
import { Bot, CheckCircle2, Cpu, Send, Settings, ShieldAlert, Sparkles, Wrench } from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import type { ChatMessage } from '../lib/types';

const TEMPLATES = [
  {
    title: 'تحلیل کامل این ماه',
    prompt: 'یک گزارش تحلیلی دقیق از وضعیت مالی این ماه، نرخ پس‌انداز، بیشترین هزینه‌ها و وضعیت بودجه‌های من بده.',
  },
  {
    title: 'پیگیری فاکتورهای باز فریلنسری',
    prompt: 'پروژه‌های فعال و فاکتورهای پرداخت‌نشده من کدام‌ها هستند؟ برای هر کارفرمای دارای مانده یک پیام پیگیری محترمانه بنویس.',
  },
  {
    title: 'ثبت سریع با هوش مصنوعی',
    prompt: '۴۸۰ هزار تومن خرید کتاب و قهوه از کارت بلوبانک ثبت کن',
  },
  {
    title: 'بررسی باند مالی و اشتراک‌ها',
    prompt: 'با نرخ هزینه فعلی دارایی من چند ماه دوام می‌آورد (Runway) و چه بدهی‌ها یا اشتراک‌هایی در پیش دارم؟',
  },
];

export const AiCopilotPage: React.FC = () => {
  const { aiProviders, setPage, refreshAll } = useApp();
  const [providerId, setProviderId] = useState('');
  const [autoExecute, setAutoExecute] = useState(false);
  const [input, setInput] = useState('');
  const [sending, setSending] = useState(false);
  const [messages, setMessages] = useState<ChatMessage[]>([
    {
      id: 'intro',
      role: 'assistant',
      content:
        'خوش آمدید به استودیوی دستیار هوشمند نِرو ✨\n\nمن مستقیماً به ۲۴ ابزار زنده حسابداری (مانند بررسی دارایی، ثبت تراکنش، فاکتورها، پروژه‌ها و بودجه‌ها) دسترسی دارم. می‌توانید هر مدل متن‌باز محلی (مثل Ollama / Qwen / DeepSeek / Llama / LM Studio) یا هر API سازگار با OpenAI / OpenRouter / Claude / Gemini را در تنظیمات به من متصل کنید — و حتی بدون اینترنت هم در حالت هوشمند آفلاین کار می‌کنم!',
      provider_name: 'دستیار هوشمند نِرو',
      timestamp: new Date().toISOString(),
    },
  ]);
  const endRef = useRef<HTMLDivElement>(null);

  const send = async (override?: string) => {
    const text = (override ?? input).trim();
    if (!text || sending) return;
    const uMsg: ChatMessage = {
      id: `u_${Date.now()}`,
      role: 'user',
      content: text,
      timestamp: new Date().toISOString(),
    };
    const next = [...messages, uMsg];
    setMessages(next);
    setInput('');
    setSending(true);
    setTimeout(() => endRef.current?.scrollIntoView({ behavior: 'smooth' }), 40);

    try {
      const resp = await api.aiChat({
        messages: next.filter((m) => m.id !== 'intro').map((m) => ({ role: m.role, content: m.content })),
        provider_id: providerId || undefined,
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
      await refreshAll();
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
        {/* Chat Header */}
        <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-3.5">
          <div className="flex items-center gap-2.5">
            <div className="ai-gradient flex h-9 w-9 items-center justify-center rounded-xl text-white">
              <Sparkles className="h-4.5 w-4.5" />
            </div>
            <div>
              <div className="text-sm font-bold">گفتگو با دستیار مالی هوشمند</div>
              <div className="text-[11px] text-[var(--text-muted)]">Function Calling بومی روی دیتابیس حسابداری شما</div>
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

        {/* Messages */}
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
                    <div className="text-[10px] font-bold text-indigo-400">ابزارهای اجرا شده توسط هوش مصنوعی:</div>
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
              در حال تحلیل درخواست و فراخوانی ابزارهای مالی...
            </div>
          )}
          <div ref={endRef} />
        </div>

        {/* Input Composer */}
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
            placeholder="هر سوالی از وضعیت مالی بپرسید یا دستور ثبت تراکنش، بودجه و فاکتور بدهید..."
            className="input-field !py-3"
          />
          <button type="submit" disabled={sending || !input.trim()} className="btn-primary !px-5 !py-3">
            <Send className="h-4 w-4" />
            ارسال
          </button>
        </form>
      </div>

      {/* Side Panel: Prompts & Safety Policy */}
      <div className="flex flex-col gap-4 lg:col-span-4 xl:col-span-3 overflow-y-auto">
        <div className="surface-card p-4 space-y-3">
          <div className="flex items-center gap-2 text-xs font-bold">
            <ShieldAlert className="h-4 w-4 text-amber-400" />
            سیاست ایمنی دستیار داخلی
          </div>
          <label className="flex cursor-pointer items-start gap-2.5 text-xs text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={autoExecute}
              onChange={(e) => setAutoExecute(e.target.checked)}
              className="mt-0.5 accent-indigo-500"
            />
            <span>
              اجرای خودکار تراکنش‌های زیر سقف (در غیر این صورت همه عملیات نوشتنی ابتدا به <b>صف تایید انسان</b> می‌روند)
            </span>
          </label>
        </div>

        <div className="surface-card p-4 space-y-2.5">
          <div className="text-xs font-bold">پیشنهادهای سریع</div>
          {TEMPLATES.map((t) => (
            <button
              key={t.title}
              onClick={() => send(t.prompt)}
              className="surface-inset w-full p-3 text-right transition hover:border-indigo-500/40 cursor-pointer"
            >
              <div className="text-xs font-bold text-indigo-400">{t.title}</div>
              <div className="mt-1 line-clamp-2 text-[11px] text-[var(--text-secondary)]">{t.prompt}</div>
            </button>
          ))}
        </div>
      </div>
    </div>
  );
};
