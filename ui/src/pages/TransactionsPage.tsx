import React, { useCallback, useEffect, useState } from 'react';
import {
  ArrowDownLeft,
  ArrowLeftRight,
  ArrowUpRight,
  Bot,
  Download,
  MessageSquareText,
  Pencil,
  Plus,
  Search,
  Sparkles,
  Trash2,
  Wand2,
} from 'lucide-react';
import { api, downloadFromApi } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { APP_META, IS_CORPORATE_APP, IS_FREELANCE_APP } from '../lib/edition';
import { fmtDigits, fmtMoney } from '../lib/format';
import type { Transaction } from '../lib/types';

export const TransactionsPage: React.FC = () => {
  const { accounts, categories, costCenters, settings, isPersonalMode, openQuickAdd, setSmsModalOpen, setEditingTx, refreshAll, refreshTrigger, pushToast } = useApp();
  const [txs, setTxs] = useState<Transaction[]>([]);
  const [kind, setKind] = useState('all');
  const [accountId, setAccountId] = useState('');
  const [categoryId, setCategoryId] = useState('');
  const [costCenterId, setCostCenterId] = useState('');
  const [source, setSource] = useState('');
  const [search, setSearch] = useState('');
  const [quickLine, setQuickLine] = useState('');
  const [quickSaving, setQuickSaving] = useState(false);

  const load = useCallback(async () => {
    const data = await api.listTransactions({
      kind: kind === 'all' ? undefined : kind,
      account_id: accountId || undefined,
      category_id: categoryId || undefined,
      cost_center_id: costCenterId || undefined,
      source: source || undefined,
      search: search.trim() || undefined,
      limit: 250,
    });
    setTxs(data);
  }, [kind, accountId, categoryId, source, search]);

  useEffect(() => {
    load().catch(() => {});
  }, [load, refreshTrigger]);

  const handleQuickLine = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!quickLine.trim() || quickSaving) return;
    setQuickSaving(true);
    try {
      const parsed = await api.parsePersian(quickLine.trim());
      if (!parsed.amount || !parsed.matched_account_id) {
        pushToast('مبلغ یا حساب تشخیص داده نشد', 'مثلاً بنویسید: «۲۵۰ هزار تومن ناهار از بلوبانک»', 'error');
        return;
      }
      if (parsed.kind === 'transfer' && parsed.matched_to_account_id) {
        await api.transferFunds({
          from_account_id: parsed.matched_account_id,
          to_account_id: parsed.matched_to_account_id,
          amount: parsed.amount,
          title: parsed.title,
        });
      } else {
        await api.createTransaction({
          kind: parsed.kind === 'transfer' ? 'expense' : parsed.kind,
          amount: parsed.amount,
          account_id: parsed.matched_account_id,
          category_id: parsed.matched_category_id ?? undefined,
          title: parsed.title,
        });
      }
      setQuickLine('');
      pushToast('ثبت هوشمند انجام شد', `${parsed.title} • ${fmtMoney(parsed.amount, parsed.currency, settings)}`, 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت ناموفق بود', 'error');
    } finally {
      setQuickSaving(false);
    }
  };

  const handleDelete = async (tx: Transaction) => {
    if (!confirm(`آیا تراکنش «${tx.title}» حذف شود؟ موجودی حساب به‌طور خودکار اصلاح خواهد شد.`)) return;
    await api.deleteTransaction(tx.id);
    pushToast('تراکنش حذف شد', 'موجودی حساب به حالت قبل برگشت', 'info');
    await refreshAll();
  };

  // Group transactions by Jalali date
  const grouped = txs.reduce<Record<string, Transaction[]>>((acc, tx) => {
    const k = tx.jalali_date;
    if (!acc[k]) acc[k] = [];
    acc[k].push(tx);
    return acc;
  }, {});

  const totalIn = txs.filter((t) => t.kind === 'income').reduce((s, t) => s + t.amount_irt, 0);
  const totalOut = txs.filter((t) => t.kind === 'expense').reduce((s, t) => s + t.amount_irt, 0);

  return (
    <div className="animate-in space-y-5 pb-8">
      {/* Inline Natural Persian One-Line Smart Bar */}
      <form
        onSubmit={handleQuickLine}
        className="ai-glow-border flex flex-wrap items-center gap-3 rounded-2xl bg-[var(--bg-surface)] p-3.5"
      >
        <div className="ai-gradient flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-white">
          <Wand2 className="h-4.5 w-4.5" />
        </div>
        <input
          value={quickLine}
          onChange={(e) => setQuickLine(e.target.value)}
          placeholder={
            isPersonalMode
              ? 'ثبت یک‌خطی فارسی: «۱۸۰ هزار تومن کافه از بلو» یا «واریز ۳۵ میلیون حقوق به ملی» و Enter بزنید...'
              : 'ثبت یک‌خطی فارسی: «۱۸۰ هزار تومن کافه از بلو» یا «دریافت ۱۰ میلیون از آرتا به ملت» و Enter بزنید...'
          }
          className="min-w-[240px] flex-1 bg-transparent text-xs font-medium text-[var(--text-primary)] placeholder:text-[var(--text-muted)] outline-none"
        />
        <div className="flex items-center gap-2">
          <button type="submit" disabled={quickSaving || !quickLine.trim()} className="btn-primary !py-2 !text-xs">
            {quickSaving ? 'در حال ثبت...' : 'ثبت هوشمند'}
          </button>
          <button type="button" onClick={() => setSmsModalOpen(true)} className="btn-ghost !py-2 !text-xs">
            <MessageSquareText className="h-3.5 w-3.5 text-emerald-400" />
            پیامک بانکی
          </button>
          <button type="button" onClick={() => openQuickAdd('expense')} className="btn-ghost !py-2 !text-xs">
            <Plus className="h-3.5 w-3.5" />
            فرم کامل
          </button>
        </div>
      </form>

      {/* Filters & Summary Strip */}
      <div className="surface-card p-4 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-3">
          {/* Kind pills */}
          <div className="flex items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
            {[
              { id: 'all', label: 'همه' },
              { id: 'expense', label: 'هزینه‌ها' },
              { id: 'income', label: 'درآمدها' },
              { id: 'transfer', label: 'انتقال‌ها' },
            ].map((tab) => (
              <button
                key={tab.id}
                onClick={() => setKind(tab.id)}
                className={`rounded-lg px-3 py-1.5 text-xs font-semibold transition cursor-pointer ${
                  kind === tab.id
                    ? 'bg-indigo-500 text-white'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                {tab.label}
              </button>
            ))}
          </div>

          {/* Search & Export */}
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative">
              <Search className="pointer-events-none absolute top-1/2 right-3 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
              <input
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder={
                  IS_FREELANCE_APP
                    ? 'جستجو در عنوان، پروژه، کارفرما...'
                    : IS_CORPORATE_APP
                    ? 'جستجو در عنوان، شرح سند یا هزینه...'
                    : 'جستجو در عنوان یا یادداشت...'
                }
                className="input-field !w-56 !py-1.5 !pr-9 !text-xs"
              />
            </div>

            <select value={accountId} onChange={(e) => setAccountId(e.target.value)} className="input-field !w-auto !py-1.5 !text-xs">
              <option value="">همه حساب‌ها</option>
              {accounts.map((a) => (
                <option key={a.id} value={a.id}>
                  {a.name}
                </option>
              ))}
            </select>

            <select value={categoryId} onChange={(e) => setCategoryId(e.target.value)} className="input-field !w-auto !py-1.5 !text-xs">
              <option value="">همه دسته‌ها</option>
              {categories.map((c) => (
                <option key={c.id} value={c.id}>
                  {c.name}
                </option>
              ))}
            </select>

            {IS_CORPORATE_APP && costCenters.length > 0 && (
              <select value={costCenterId} onChange={(e) => setCostCenterId(e.target.value)} className="input-field !w-auto !py-1.5 !text-xs">
                <option value="">همه مراکز هزینه</option>
                {costCenters.map((cc) => (
                  <option key={cc.id} value={cc.id}>
                    {cc.code} — {cc.name}
                  </option>
                ))}
              </select>
            )}

            {(!isPersonalMode || settings.show_developer_hub) && (
              <select value={source} onChange={(e) => setSource(e.target.value)} className="input-field !w-auto !py-1.5 !text-xs">
                <option value="">همه ثبت‌کننده‌ها</option>
                <option value="human_ui">انسان (رابط کاربری)</option>
                <option value="ai_copilot">دستیار هوشمند AI</option>
                <option value="mcp_agent">ایجنت MCP</option>
                <option value="rest_api">REST API</option>
              </select>
            )}

            <button
              type="button"
              onClick={async () => {
                try {
                  await downloadFromApi('/api/v1/export/csv', `${APP_META.mcpServerName}-transactions.csv`);
                  pushToast('فایل اکسل CSV دانلود شد', '', 'success');
                } catch (err) {
                  pushToast('خطا در دانلود CSV', err instanceof Error ? err.message : 'نامشخص', 'error');
                }
              }}
              className="btn-ghost !py-1.5 !text-xs"
            >
              <Download className="h-3.5 w-3.5" />
              اکسل CSV
            </button>
          </div>
        </div>

        <div className="flex flex-wrap items-center gap-5 border-t border-[var(--border-subtle)] pt-3 text-xs">
          <span className="text-[var(--text-muted)]">
            تعداد نتایج: <b className="tnum text-[var(--text-primary)]">{fmtDigits(txs.length, settings.persian_digits)}</b>
          </span>
          <span className="text-[var(--text-muted)]">
            جمع ورودی: <b className="tnum text-emerald-400">{fmtMoney(totalIn, 'IRT', settings)}</b>
          </span>
          <span className="text-[var(--text-muted)]">
            جمع خروجی: <b className="tnum text-rose-400">{fmtMoney(totalOut, 'IRT', settings)}</b>
          </span>
          <span className="text-[var(--text-muted)]">
            خالص فیلتر: <b className="tnum text-indigo-400">{fmtMoney(totalIn - totalOut, 'IRT', settings, true)}</b>
          </span>
        </div>
      </div>

      {/* Grouped Jalali Ledger */}
      <div className="space-y-4">
        {Object.entries(grouped).map(([jdate, items]) => {
          const dayNet = items.reduce(
            (s, t) => (t.kind === 'income' ? s + t.amount_irt : t.kind === 'expense' ? s - t.amount_irt : s),
            0
          );
          return (
            <div key={jdate} className="surface-card overflow-hidden">
              <div className="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 px-5 py-2.5 text-xs">
                <span className="tnum font-bold">{fmtDigits(jdate, settings.persian_digits)}</span>
                <span className={`tnum font-semibold ${dayNet >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
                  تراز روز: {fmtMoney(dayNet, 'IRT', settings, true)}
                </span>
              </div>
              <div className="divide-y divide-[var(--border-subtle)]">
                {items.map((t) => (
                  <div
                    key={t.id}
                    onClick={() => setEditingTx(t)}
                    className="group flex cursor-pointer items-center justify-between gap-4 px-5 py-3.5 transition hover:bg-[var(--bg-surface-2)]/40"
                  >
                    <div className="flex items-center gap-3.5 min-w-0">
                      <div
                        className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl"
                        style={{
                          backgroundColor:
                            t.kind === 'income'
                              ? 'rgba(16,185,129,0.14)'
                              : t.kind === 'transfer'
                                ? 'rgba(99,102,241,0.14)'
                                : `${t.category_color || '#f43f5e'}20`,
                        }}
                      >
                        {t.kind === 'income' ? (
                          <ArrowDownLeft className="h-4.5 w-4.5 text-emerald-400" />
                        ) : t.kind === 'transfer' ? (
                          <ArrowLeftRight className="h-4.5 w-4.5 text-indigo-400" />
                        ) : (
                          <ArrowUpRight className="h-4.5 w-4.5" style={{ color: t.category_color || '#f43f5e' }} />
                        )}
                      </div>
                      <div className="min-w-0">
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="truncate text-sm font-semibold">{t.title}</span>
                          {t.project_title && (
                            <span className="rounded-md bg-amber-500/15 px-2 py-0.5 text-[10px] font-semibold text-amber-400">
                              پروژه: {t.project_title}
                            </span>
                          )}
                          {t.source !== 'human_ui' && (
                            <span className="inline-flex items-center gap-1 rounded-md bg-indigo-500/15 px-2 py-0.5 text-[10px] font-semibold text-indigo-400">
                              {t.source === 'ai_copilot' ? <Sparkles className="h-2.5 w-2.5" /> : <Bot className="h-2.5 w-2.5" />}
                              {t.actor_name}
                            </span>
                          )}
                        </div>
                        <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-[var(--text-muted)]">
                          <span>{t.account_name}</span>
                          {t.to_account_name && <span>← {t.to_account_name}</span>}
                          {t.category_name && (
                            <>
                              <span>•</span>
                              <span>{t.category_name}</span>
                            </>
                          )}
                          {t.notes && (
                            <>
                              <span>•</span>
                              <span className="truncate max-w-xs">{t.notes}</span>
                            </>
                          )}
                        </div>
                      </div>
                    </div>

                    <div className="flex items-center gap-3 shrink-0">
                      <div className="text-left">
                        <div
                          className={`tnum text-sm font-extrabold ${
                            t.kind === 'income'
                              ? 'text-emerald-400'
                              : t.kind === 'transfer'
                                ? 'text-indigo-400'
                                : 'text-[var(--text-primary)]'
                          }`}
                        >
                          {t.kind === 'income' ? '+' : t.kind === 'expense' ? '-' : ''}
                          {fmtMoney(t.amount, t.currency, settings)}
                        </div>
                        {t.currency !== 'IRT' && (
                          <div className="tnum text-[11px] text-[var(--text-muted)]">
                            ≈ {fmtMoney(t.amount_irt, 'IRT', settings)}
                          </div>
                        )}
                      </div>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          setEditingTx(t);
                        }}
                        title="ویرایش تراکنش"
                        className="opacity-0 group-hover:opacity-100 flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-indigo-500/15 hover:text-indigo-400 transition cursor-pointer"
                      >
                        <Pencil className="h-3.5 w-3.5" />
                      </button>
                      <button
                        onClick={(e) => {
                          e.stopPropagation();
                          handleDelete(t);
                        }}
                        title="حذف و برگشت موجودی"
                        className="opacity-0 group-hover:opacity-100 flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-rose-500/15 hover:text-rose-400 transition cursor-pointer"
                      >
                        <Trash2 className="h-4 w-4" />
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          );
        })}

        {txs.length === 0 && (
          <div className="surface-card py-16 text-center text-sm text-[var(--text-muted)]">
            تراکنشی با این فیلتر یافت نشد.
          </div>
        )}
      </div>
    </div>
  );
};
