import React, { useEffect, useState } from 'react';
import {
  Activity,
  Bot,
  Check,
  Code2,
  Copy,
  History,
  KeyRound,
  Play,
  Plus,
  ShieldCheck,
  Terminal,
  Trash2,
  Webhook,
  X,
} from 'lucide-react';
import { api, getApiBase } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META } from '../lib/edition';
import { fmtDigits, fmtMoney, POLICY_LABELS, relativeTimeFa, toLatinDigits } from '../lib/format';
import type { AgentKey, AgentPolicy, AuditLogEntry, ToolSpec, WebhookConfig } from '../lib/types';

export const AgentHubPage: React.FC = () => {
  const { accounts, proposals, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<'queue' | 'mcp' | 'keys' | 'webhooks' | 'audit'>('queue');

  const [tools, setTools] = useState<ToolSpec[]>([]);
  const [keys, setKeys] = useState<AgentKey[]>([]);
  const [webhooks, setWebhooks] = useState<WebhookConfig[]>([]);
  const [audits, setAudits] = useState<AuditLogEntry[]>([]);

  // MCP Snippet tab
  const [snippetTab, setSnippetTab] = useState<'claude' | 'cursor' | 'http_mcp' | 'python' | 'curl'>('claude');
  const [copiedId, setCopiedId] = useState<string | null>(null);

  // Interactive Tool Playground
  const [selectedTool, setSelectedTool] = useState('get_financial_overview');
  const [toolArgsJson, setToolArgsJson] = useState('{}');
  const [toolOutput, setToolOutput] = useState('');
  const [runningTool, setRunningTool] = useState(false);

  // New Agent Key form
  const [keyName, setKeyName] = useState('');
  const [keyPolicy, setKeyPolicy] = useState<AgentPolicy>('propose_only');
  const [keyLimit, setKeyLimit] = useState('2000000');
  const [freshRawKey, setFreshRawKey] = useState<string | null>(null);

  // New Webhook form
  const [whName, setWhName] = useState('');
  const [whUrl, setWhUrl] = useState('');

  useEffect(() => {
    Promise.all([
      api.listAgentTools(),
      api.listAgentKeys(),
      api.listWebhooks(),
      api.listAuditLogs(80),
    ])
      .then(([t, k, w, a]) => {
        setTools(t.tools);
        setKeys(k);
        setWebhooks(w);
        setAudits(a);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  const port = settings.api_port || APP_META.defaultPort;
  const baseUrl = `http://127.0.0.1:${port}`;
  const serverKey = APP_META.mcpServerName;

  const copyText = (id: string, text: string) => {
    navigator.clipboard?.writeText(text);
    setCopiedId(id);
    pushToast('کپی شد', 'در کلیپ‌بورد ذخیره شد', 'success');
    setTimeout(() => setCopiedId(null), 1800);
  };

  const snippets: Record<typeof snippetTab, { title: string; code: string }> = {
    claude: {
      title: `Claude Desktop — سرور MCP کاملاً محلی (${APP_META.nameFa})`,
      code: JSON.stringify(
        {
          mcpServers: {
            [serverKey]: {
              command: `${APP_META.installDirWin}\\${APP_META.mcpBinaryExe}`,
              env: {
                NERO_API_KEY: 'nh_live_YOUR_AGENT_KEY',
                NERO_AGENT_NAME: 'Claude Desktop (Local)',
              },
            },
          },
        },
        null,
        2
      ),
    },
    cursor: {
      title: `Cursor / Antigravity / Hermes — MCP محلی روی 127.0.0.1:${port}`,
      code: JSON.stringify(
        {
          mcpServers: {
            [serverKey]: {
              url: `${baseUrl}/mcp`,
              headers: {
                Authorization: 'Bearer nh_live_YOUR_AGENT_KEY',
              },
            },
          },
        },
        null,
        2
      ),
    },
    http_mcp: {
      title: 'فراخوانی مستقیم MCP روی HTTP (JSON-RPC 2.0)',
      code: `curl -X POST ${baseUrl}/mcp \\
  -H "Content-Type: application/json" \\
  -H "Authorization: Bearer nh_live_YOUR_AGENT_KEY" \\
  -d '{
    "jsonrpc": "2.0",
    "id": 1,
    "method": "tools/call",
    "params": {
      "name": "record_transaction",
      "arguments": {
        "kind": "expense",
        "amount": 250000,
        "account_id": "${accounts[0]?.id ?? 'acc_main'}",
        "title": "قهوه کاری",
        "reason": "ثبت شده توسط ایجنت شخصی"
      }
    }
  }'`,
    },
    python: {
      title: 'Python Agent / Open-Source LLM (Ollama + Nero Hesab SDK)',
      code: `from nero_hesab_sdk import NeroHesabClient

client = NeroHesabClient(
    base_url="${baseUrl}",
    api_key="nh_live_YOUR_AGENT_KEY"
)

# 1. دریافت وضعیت مالی و دارایی
overview = client.get_overview()
print("خالص دارایی:", overview["total_net_worth_irt"])

# 2. تحلیل جمله فارسی و ثبت (یا ارسال به صف تایید انسان)
parsed = client.parse_persian("۲۸۰ هزار تومن کافه از بلوبانک")
res = client.call_tool("record_transaction", {
    "kind": parsed["kind"],
    "amount": parsed["amount"],
    "account_id": parsed["matched_account_id"],
    "title": parsed["title"],
    "reason": "ثبت خودکار از پیام تلگرام"
})
print(res)`,
    },
    curl: {
      title: 'REST API + OpenAPI 3.1 + SSE Realtime',
      code: `# دریافت خلاصه مالی
curl ${baseUrl}/api/v1/overview

# دریافت مشخصات کامل OpenAPI 3.1 (برای اتصال به OpenAI Actions / n8n / LangChain)
curl ${baseUrl}/api/v1/openapi.json

# دریافت استریم زنده رویدادهای مالی (Server-Sent Events)
curl -N ${baseUrl}/api/v1/events`,
    },
  };

  const runTool = async () => {
    setRunningTool(true);
    setToolOutput('');
    try {
      const parsedArgs = JSON.parse(toolArgsJson || '{}');
      const res = await api.executeAgentTool(selectedTool, parsedArgs);
      setToolOutput(JSON.stringify(res, null, 2));
      await refreshAll();
    } catch (err) {
      setToolOutput(JSON.stringify({ error: err instanceof Error ? err.message : String(err) }, null, 2));
    } finally {
      setRunningTool(false);
    }
  };

  const createKey = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!keyName.trim()) return;
    try {
      const created = await api.createAgentKey({
        name: keyName.trim(),
        policy: keyPolicy,
        auto_limit_irt: Number(toLatinDigits(keyLimit).replace(/,/g, '')) || 2_000_000,
      });
      setFreshRawKey(created.raw_key ?? null);
      setKeyName('');
      pushToast('کلید ایجنت ساخته شد', 'این کلید را در جای امنی کپی کنید', 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ساخت کلید', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    }
  };

  const createHook = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!whName.trim() || !whUrl.trim()) return;
    try {
      await api.createWebhook({
        name: whName.trim(),
        url: whUrl.trim(),
        events: ['transaction.created', 'invoice.paid', 'proposal.created'],
      });
      setWhName('');
      setWhUrl('');
      pushToast('وب‌هوک ثبت شد', whName, 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت وب‌هوک', err instanceof Error ? err.message : 'آدرس یا اطلاعات نامعتبر است', 'error');
    }
  };

  const pendingProposals = proposals.filter((p) => p.status === 'pending');
  const historyProposals = proposals.filter((p) => p.status !== 'pending');

  return (
    <div className="animate-in space-y-5 pb-8">
      {/* Agent-First Live Endpoints Hero */}
      <div className="ai-glow-border rounded-2xl bg-[var(--bg-surface)] p-5">
        <div className="flex flex-wrap items-center justify-between gap-4">
          <div className="flex items-center gap-3.5">
            <div className="ai-gradient flex h-12 w-12 items-center justify-center rounded-2xl text-white shadow-lg shadow-indigo-500/30">
              <Bot className="h-6 w-6" />
            </div>
            <div>
              <div className="flex flex-wrap items-center gap-2">
                <h2 className="text-base font-black">مرکز MCP محلی و اتصال ایجنت ({APP_META.nameFa})</h2>
                <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-[11px] font-bold text-emerald-400">
                  <span className="h-1.5 w-1.5 rounded-full bg-emerald-400 animate-pulse" />
                  ۱۰۰٪ محلی روی سیستم شما (127.0.0.1)
                </span>
              </div>
              <p className="mt-1 text-xs text-[var(--text-secondary)]">
                سرور MCP اختصاصی {APP_META.nameFa} فقط روی کامپیوتر خودتان اجرا می‌شود (بدون اینترنت و بدون دسترسی بیرونی). می‌توانید Claude Desktop، Cursor، Antigravity، Hermes یا مدل محلی Ollama را مستقیم وصل کنید.
              </p>
            </div>
          </div>
          <div className="flex flex-wrap gap-2 text-[11px]" dir="ltr">
            <button
              onClick={() => copyText('mcp_url', `${baseUrl}/mcp`)}
              className="btn-ghost !py-1.5 !text-[11px] font-mono"
            >
              {copiedId === 'mcp_url' ? <Check className="h-3.5 w-3.5 text-emerald-400" /> : <Copy className="h-3.5 w-3.5" />}
              MCP: {baseUrl}/mcp
            </button>
            <a
              href={`${getApiBase()}/api/v1/openapi.json`}
              target="_blank"
              rel="noreferrer"
              className="btn-ghost !py-1.5 !text-[11px] font-mono"
            >
              OpenAPI 3.1 ↗
            </a>
          </div>
        </div>

        {/* Navigation Tabs */}
        <div className="mt-5 flex flex-wrap gap-1.5 border-t border-[var(--border-subtle)] pt-4">
          {[
            { id: 'queue' as const, label: 'صندوق تایید ایجنت', icon: ShieldCheck, badge: pendingProposals.length },
            { id: 'mcp' as const, label: `اتصال MCP محلی (${fmtDigits(tools.length, settings.persian_digits)} ابزار)`, icon: Terminal, badge: tools.length },
            { id: 'keys' as const, label: 'کلیدهای API و امنیت', icon: KeyRound, badge: keys.length },
            { id: 'webhooks' as const, label: 'وب‌هوک‌ها', icon: Webhook, badge: webhooks.length },
            { id: 'audit' as const, label: 'لاگ ممیزی زنده', icon: History },
          ].map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`flex items-center gap-2 rounded-xl px-3.5 py-2 text-xs font-semibold transition cursor-pointer ${
                  tab === t.id
                    ? 'bg-indigo-500 text-white shadow-sm'
                    : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{t.label}</span>
                {t.badge !== undefined && t.badge > 0 && (
                  <span className="tnum rounded-full bg-black/20 px-1.5 py-0.5 text-[10px]">
                    {fmtDigits(t.badge, settings.persian_digits)}
                  </span>
                )}
              </button>
            );
          })}
        </div>
      </div>

      {/* TAB 1: HUMAN-IN-THE-LOOP APPROVAL QUEUE */}
      {tab === 'queue' && (
        <div className="space-y-4">
          {pendingProposals.length === 0 ? (
            <div className="surface-card py-14 text-center space-y-2">
              <ShieldCheck className="mx-auto h-10 w-10 text-emerald-400" />
              <div className="text-sm font-bold">همه پیشنهادهای ایجنت‌ها بررسی شده‌اند!</div>
              <p className="text-xs text-[var(--text-muted)]">
                هر زمان ایجنت متصل به MCP یا REST API پیشنهادی ارسال کند، بلافاصله در این بخش ظاهر می‌شود.
              </p>
            </div>
          ) : (
            <div className="space-y-3">
              <h3 className="text-xs font-bold text-[var(--text-secondary)]">منتظر تایید شما ({fmtDigits(pendingProposals.length, settings.persian_digits)})</h3>
              {pendingProposals.map((p) => (
                <div key={p.id} className="surface-card ai-glow-border p-5 space-y-3.5">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="space-y-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <span className="rounded-lg bg-indigo-500/15 px-2.5 py-0.5 text-[11px] font-bold text-indigo-400">
                          🤖 {p.agent_name}
                        </span>
                        <span className="rounded-md bg-[var(--bg-surface-2)] px-2 py-0.5 font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">
                          {p.action_type}
                        </span>
                        <span className="text-[11px] text-[var(--text-muted)]">
                          {relativeTimeFa(p.created_at, settings.persian_digits)}
                        </span>
                      </div>
                      <div className="text-sm font-bold">{p.summary_fa}</div>
                      {p.reason && (
                        <div className="rounded-xl bg-[var(--bg-surface-2)] px-3 py-2 text-xs text-[var(--text-secondary)]">
                          💬 توضیح ایجنت: «{p.reason}»
                        </div>
                      )}
                    </div>
                    <div className="flex items-center gap-2 shrink-0">
                      <button
                        onClick={async () => {
                          try {
                            await api.approveProposal(p.id);
                            pushToast('تایید و اجرا شد', p.summary_fa, 'success');
                            await refreshAll();
                          } catch (err) {
                            pushToast('خطا در اجرا', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
                          }
                        }}
                        className="flex items-center gap-1.5 rounded-xl bg-emerald-500 px-4 py-2 text-xs font-bold text-white hover:bg-emerald-400 transition cursor-pointer"
                      >
                        <Check className="h-4 w-4" />
                        تایید و اجرا
                      </button>
                      <button
                        onClick={async () => {
                          try {
                            await api.rejectProposal(p.id);
                            pushToast('رد شد', p.summary_fa, 'info');
                            await refreshAll();
                          } catch (err) {
                            pushToast('خطا', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
                          }
                        }}
                        className="btn-ghost !py-2 !text-xs text-rose-400"
                      >
                        <X className="h-4 w-4" />
                        رد کردن
                      </button>
                    </div>
                  </div>

                  <details className="text-xs">
                    <summary className="cursor-pointer text-[11px] text-[var(--text-muted)] hover:text-[var(--text-primary)]">
                      مشاهده Payload فنی JSON
                    </summary>
                    <pre
                      className="mt-2 overflow-x-auto rounded-xl bg-black/30 p-3 font-mono text-[11px] text-indigo-300"
                      dir="ltr"
                    >
                      {JSON.stringify(p.payload, null, 2)}
                    </pre>
                  </details>
                </div>
              ))}
            </div>
          )}

          {historyProposals.length > 0 && (
            <div className="surface-card p-5 space-y-3">
              <h3 className="text-xs font-bold text-[var(--text-secondary)]">تاریخچه بررسی‌شده‌ها</h3>
              <div className="divide-y divide-[var(--border-subtle)]">
                {historyProposals.slice(0, 10).map((p) => (
                  <div key={p.id} className="flex items-center justify-between gap-3 py-2.5 text-xs">
                    <div className="min-w-0">
                      <span className="font-semibold">{p.summary_fa}</span>
                      <span className="mr-2 text-[11px] text-[var(--text-muted)]">({p.agent_name})</span>
                    </div>
                    <span
                      className={`shrink-0 rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
                        p.status === 'approved' ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                      }`}
                    >
                      {p.status === 'approved' ? 'تایید و اجرا شد' : 'رد شده'}
                    </span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {/* TAB 2: MCP CONFIG GENERATOR & LIVE TOOL PLAYGROUND */}
      {tab === 'mcp' && (
        <div className="grid grid-cols-1 gap-5 xl:grid-cols-12">
          {/* Code Snippets */}
          <div className="surface-card p-5 space-y-4 xl:col-span-6">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Code2 className="h-4.5 w-4.5 text-indigo-400" />
                <h3 className="text-sm font-bold">پیکربندی آماده اتصال به ایجنت‌ها</h3>
              </div>
              <button
                onClick={() => copyText('snippet', snippets[snippetTab].code)}
                className="btn-ghost !py-1.5 !text-xs"
              >
                {copiedId === 'snippet' ? <Check className="h-3.5 w-3.5 text-emerald-400" /> : <Copy className="h-3.5 w-3.5" />}
                کپی کد
              </button>
            </div>

            <div className="flex flex-wrap gap-1.5">
              {(
                [
                  ['claude', 'Claude Desktop'],
                  ['cursor', 'Cursor / Antigravity'],
                  ['http_mcp', 'HTTP MCP'],
                  ['python', 'Python SDK'],
                  ['curl', 'REST / SSE'],
                ] as const
              ).map(([id, lbl]) => (
                <button
                  key={id}
                  onClick={() => setSnippetTab(id)}
                  className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
                    snippetTab === id
                      ? 'bg-indigo-500 text-white'
                      : 'bg-[var(--bg-surface-2)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                  }`}
                >
                  {lbl}
                </button>
              ))}
            </div>

            <div className="text-xs font-semibold text-indigo-400">{snippets[snippetTab].title}</div>
            <pre
              className="max-h-[340px] overflow-auto rounded-2xl border border-[var(--border-subtle)] bg-[#07090e] p-4 font-mono text-[11px] leading-relaxed text-slate-200"
              dir="ltr"
            >
              {snippets[snippetTab].code}
            </pre>
          </div>

          {/* Live Tool Playground */}
          <div className="surface-card p-5 space-y-4 xl:col-span-6">
            <div className="flex items-center justify-between">
              <div className="flex items-center gap-2">
                <Activity className="h-4.5 w-4.5 text-emerald-400" />
                <h3 className="text-sm font-bold">آزمایشگاه زنده ابزارهای MCP ({fmtDigits(tools.length, settings.persian_digits)} ابزار)</h3>
              </div>
              <button onClick={runTool} disabled={runningTool} className="btn-primary !py-1.5 !text-xs">
                <Play className="h-3.5 w-3.5" />
                {runningTool ? 'در حال اجرا...' : 'اجرای ابزار'}
              </button>
            </div>

            <select
              value={selectedTool}
              onChange={(e) => {
                setSelectedTool(e.target.value);
                setToolArgsJson('{}');
              }}
              className="input-field font-mono text-xs"
              dir="ltr"
            >
              {tools.map((t) => (
                <option key={t.name} value={t.name}>
                  {t.is_write ? '[WRITE] ' : '[READ] '}
                  {t.name}
                </option>
              ))}
            </select>

            {tools.find((t) => t.name === selectedTool) && (
              <p className="text-xs text-[var(--text-secondary)]" dir="ltr">
                {tools.find((t) => t.name === selectedTool)?.description}
              </p>
            )}

            <div>
              <label className="mb-1 block text-[11px] text-[var(--text-muted)]">ورودی JSON (arguments)</label>
              <textarea
                value={toolArgsJson}
                onChange={(e) => setToolArgsJson(e.target.value)}
                rows={4}
                className="input-field font-mono text-xs"
                dir="ltr"
              />
            </div>

            {toolOutput && (
              <pre
                className="max-h-[210px] overflow-auto rounded-2xl border border-[var(--border-subtle)] bg-[#07090e] p-3.5 font-mono text-[11px] text-emerald-300"
                dir="ltr"
              >
                {toolOutput}
              </pre>
            )}
          </div>
        </div>
      )}

      {/* TAB 3: SCOPED AGENT KEYS & POLICIES */}
      {tab === 'keys' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <div className="surface-card p-5 space-y-4 lg:col-span-5">
            <h3 className="text-sm font-bold">ساخت کلید دسترسی جدید برای ایجنت</h3>
            <form onSubmit={createKey} className="space-y-3.5">
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">نام ایجنت یا سرویس</label>
                <input
                  required
                  value={keyName}
                  onChange={(e) => setKeyName(e.target.value)}
                  placeholder="مثلاً Claude Desktop / ربات تلگرام مالی"
                  className="input-field"
                />
              </div>
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">سیاست امنیتی</label>
                <select
                  value={keyPolicy}
                  onChange={(e) => setKeyPolicy(e.target.value as AgentPolicy)}
                  className="input-field"
                >
                  <option value="propose_only">صف تایید انسان (پیشنهادی و امن‌ترین)</option>
                  <option value="auto_under_limit">اجرای خودکار زیر سقف مبلغ</option>
                  <option value="read_only">فقط خواندن و گزارش‌گیری</option>
                  <option value="full_access">دسترسی کامل (با ثبت در لاگ ممیزی)</option>
                </select>
                <p className="mt-1.5 text-[11px] text-[var(--text-muted)]">{POLICY_LABELS[keyPolicy]?.desc}</p>
              </div>
              {keyPolicy === 'auto_under_limit' && (
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">سقف اجرای خودکار (تومان)</label>
                  <input
                    value={keyLimit}
                    onChange={(e) => setKeyLimit(e.target.value)}
                    className="input-field tnum"
                    dir="ltr"
                  />
                </div>
              )}
              <button type="submit" className="btn-primary w-full">
                <Plus className="h-4 w-4" />
                ساخت کلید دسترسی (API Key)
              </button>
            </form>

            {freshRawKey && (
              <div className="rounded-2xl border border-emerald-500/40 bg-emerald-500/10 p-4 space-y-2">
                <div className="text-xs font-bold text-emerald-400">کلید شما آماده است (فقط همین یک بار نمایش داده می‌شود):</div>
                <div className="flex items-center gap-2">
                  <code className="flex-1 truncate rounded-lg bg-black/30 px-2.5 py-1.5 font-mono text-xs text-white" dir="ltr">
                    {freshRawKey}
                  </code>
                  <button
                    onClick={() => copyText('fresh_key', freshRawKey)}
                    className="rounded-lg bg-emerald-500 px-3 py-1.5 text-xs font-bold text-white cursor-pointer"
                  >
                    کپی
                  </button>
                </div>
              </div>
            )}
          </div>

          <div className="surface-card p-5 space-y-3 lg:col-span-7">
            <h3 className="text-sm font-bold">کلیدهای فعال ایجنت‌ها</h3>
            {keys.length === 0 ? (
              <div className="py-10 text-center text-xs text-[var(--text-muted)]">
                هنوز کلیدی ساخته نشده است. از فرم کنار یک کلید برای ایجنت خود بسازید.
              </div>
            ) : (
              <div className="space-y-3">
                {keys.map((k) => {
                  const meta = POLICY_LABELS[k.policy];
                  return (
                    <div key={k.id} className="surface-inset flex flex-wrap items-center justify-between gap-3 p-4">
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-bold">{k.name}</span>
                          <span className={`rounded-full border px-2 py-0.5 text-[10px] font-bold ${meta?.badgeClass}`}>
                            {meta?.label}
                          </span>
                        </div>
                        <div className="mt-1 flex items-center gap-3 text-[11px] text-[var(--text-muted)]">
                          <span className="font-mono" dir="ltr">{k.key_prefix}••••</span>
                          <span className="tnum">تعداد درخواست: {fmtDigits(k.request_count, settings.persian_digits)}</span>
                          {k.policy === 'auto_under_limit' && (
                            <span className="tnum">سقف: {fmtMoney(k.auto_limit_irt, 'IRT', settings)}</span>
                          )}
                        </div>
                      </div>
                      <div className="flex items-center gap-2">
                        <select
                          value={k.policy}
                          onChange={async (e) => {
                            await api.updateAgentKey(k.id, { policy: e.target.value as AgentPolicy });
                            pushToast('سیاست امنیتی بروزرسانی شد', k.name, 'success');
                            await refreshAll();
                          }}
                          className="input-field !w-auto !py-1 !text-[11px]"
                        >
                          <option value="read_only">فقط خواندن</option>
                          <option value="propose_only">صف تایید</option>
                          <option value="auto_under_limit">خودکار زیر سقف</option>
                          <option value="full_access">دسترسی کامل</option>
                        </select>
                        <button
                          onClick={async () => {
                            await api.deleteAgentKey(k.id);
                            pushToast('کلید لغو و حذف شد', k.name, 'info');
                            await refreshAll();
                          }}
                          className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-rose-500/15 hover:text-rose-400 cursor-pointer"
                        >
                          <Trash2 className="h-4 w-4" />
                        </button>
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 4: WEBHOOKS */}
      {tab === 'webhooks' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <form onSubmit={createHook} className="surface-card p-5 space-y-3 lg:col-span-5">
            <h3 className="text-sm font-bold">ثبت وب‌هوک جدید (Webhook)</h3>
            <p className="text-xs text-[var(--text-muted)]">
              با هر تراکنش جدید، پرداخت فاکتور یا پیشنهاد ایجنت، یک رویداد JSON به سرور، n8n یا ربات شما ارسال می‌شود.
            </p>
            <input required value={whName} onChange={(e) => setWhName(e.target.value)} placeholder="نام وب‌هوک (مثلاً اطلاع‌رسانی تلگرام)" className="input-field" />
            <input required value={whUrl} onChange={(e) => setWhUrl(e.target.value)} placeholder="https://example.com/webhook" className="input-field font-mono text-xs" dir="ltr" />
            <button type="submit" className="btn-primary w-full">ثبت وب‌هوک</button>
          </form>

          <div className="surface-card p-5 space-y-3 lg:col-span-7">
            <h3 className="text-sm font-bold">وب‌هوک‌های ثبت‌شده</h3>
            {webhooks.length === 0 ? (
              <div className="py-10 text-center text-xs text-[var(--text-muted)]">هنوز وب‌هوکی ثبت نشده است.</div>
            ) : (
              webhooks.map((w) => (
                <div key={w.id} className="surface-inset flex items-center justify-between gap-3 p-3.5 text-xs">
                  <div className="min-w-0">
                    <div className="font-bold">{w.name}</div>
                    <div className="truncate font-mono text-[11px] text-indigo-400" dir="ltr">{w.url}</div>
                  </div>
                  <button
                    onClick={async () => {
                      await api.deleteWebhook(w.id);
                      await refreshAll();
                    }}
                    className="text-rose-400 hover:bg-rose-500/15 p-2 rounded-lg cursor-pointer"
                  >
                    <Trash2 className="h-4 w-4" />
                  </button>
                </div>
              ))
            )}
          </div>
        </div>
      )}

      {/* TAB 5: AUDIT TRAIL */}
      {tab === 'audit' && (
        <div className="surface-card overflow-hidden">
          <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">
            گزارش کامل ممیزی (انسان و ایجنت‌ها)
          </div>
          <div className="divide-y divide-[var(--border-subtle)]">
            {audits.map((a) => (
              <div key={a.id} className="flex flex-wrap items-center justify-between gap-3 px-5 py-3 text-xs">
                <div className="flex items-center gap-3 min-w-0">
                  <span
                    className={`shrink-0 rounded-md px-2 py-0.5 text-[10px] font-bold ${
                      a.actor_type === 'agent'
                        ? 'bg-indigo-500/15 text-indigo-400'
                        : a.actor_type === 'ai_copilot'
                          ? 'bg-violet-500/15 text-violet-400'
                          : a.actor_type === 'human'
                            ? 'bg-emerald-500/15 text-emerald-400'
                            : 'bg-slate-500/15 text-slate-400'
                    }`}
                  >
                    {a.actor_name}
                  </span>
                  <span className="truncate font-medium">{a.summary}</span>
                </div>
                <div className="flex items-center gap-3 text-[11px] text-[var(--text-muted)] shrink-0">
                  <span className="font-mono" dir="ltr">{a.action}</span>
                  <span>{relativeTimeFa(a.created_at, settings.persian_digits)}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
