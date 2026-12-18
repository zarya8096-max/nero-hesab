import React, { useEffect, useState } from 'react';
import {
  AlertTriangle,
  BookOpen,
  CheckCircle2,
  FileSpreadsheet,
  Lock,
  Plus,
  Printer,
  Scale,
  ShieldCheck,
  Unlock,
  X,
} from 'lucide-react';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from '../lib/edition';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type {
  AccountReconciliation,
  AutoReconcileResult,
  BalanceSheetReport,
  CashFlowStatement,
  ForensicAuditReport,
  GlAccount,
  IncomeStatementReport,
  IranianStandardsReport,
  JournalEntry,
  LedgerIntegrityReport,
  Transaction,
  TrialBalanceReport,
  VatReturnReport,
} from '../lib/types';

type TabId = 'statements' | 'trial' | 'journal' | 'reconcile' | 'integrity';

export const AccountingProPage: React.FC = () => {
  const { accounts, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<TabId>(IS_PERSONAL_APP ? 'reconcile' : 'statements');
  const [tb, setTb] = useState<TrialBalanceReport | null>(null);
  const [pnl, setPnl] = useState<IncomeStatementReport | null>(null);
  const [bs, setBs] = useState<BalanceSheetReport | null>(null);
  const [cf, setCf] = useState<CashFlowStatement | null>(null);
  const [irStd, setIrStd] = useState<IranianStandardsReport | null>(null);
  const [journals, setJournals] = useState<JournalEntry[]>([]);
  const [glAccounts, setGlAccounts] = useState<GlAccount[]>([]);
  const [integrity, setIntegrity] = useState<LedgerIntegrityReport | null>(null);
  const [forensics, setForensics] = useState<ForensicAuditReport | null>(null);
  const [reconciliations, setReconciliations] = useState<AccountReconciliation[]>([]);

  // P&L Date Filter
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');

  // Bank Reconciliation State
  const [recAccId, setRecAccId] = useState('');
  const [stmtBalance, setStmtBalance] = useState('');
  const [postAdj, setPostAdj] = useState(false);
  const [recNotes, setRecNotes] = useState('');
  const [accTxs, setAccTxs] = useState<Transaction[]>([]);
  const [selectedTxIds, setSelectedTxIds] = useState<Record<string, boolean>>({});
  const [reconciling, setReconciling] = useState(false);

  // Fiscal Period Lock State
  const [lockInput, setLockInput] = useState('');
  const [lockSaving, setLockSaving] = useState(false);

  // v4.0 Auto Bank Reconciliation & VAT Pro-Rata State
  const [autoCsv, setAutoCsv] = useState('');
  const [autoStmtEndBal, setAutoStmtEndBal] = useState('');
  const [autoMark, setAutoMark] = useState(true);
  const [autoRecBusy, setAutoRecBusy] = useState(false);
  const [autoRecRes, setAutoRecRes] = useState<AutoReconcileResult | null>(null);

  const [vatExemptSales, setVatExemptSales] = useState('0');
  const [vatPriorCredit, setVatPriorCredit] = useState('0');
  const [vatRes, setVatRes] = useState<VatReturnReport | null>(null);
  const [vatBusy, setVatBusy] = useState(false);

  const runAutoReconcile = async () => {
    if (!recAccId || !autoCsv.trim()) {
      pushToast('صورتحساب لازم است', 'متن CSV صورتحساب بانکی را وارد کنید', 'error');
      return;
    }
    setAutoRecBusy(true);
    try {
      const endBal = autoStmtEndBal.trim()
        ? Number(toLatinDigits(autoStmtEndBal).replace(/,/g, ''))
        : undefined;
      const res = await api.autoReconcileBank({
        account_id: recAccId,
        csv_text: autoCsv,
        statement_ending_balance_irt: Number.isFinite(endBal) ? endBal : undefined,
        fee_tolerance_irt: 5000,
        date_window_days: 3,
        auto_mark_matched: autoMark,
      });
      setAutoRecRes(res);
      pushToast(
        'مغایرت‌گیری خودکار انجام شد',
        `${fmtDigits(res.matched_count, settings.persian_digits)} ردیف تطبیق یافت`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در مغایرت‌گیری', err instanceof Error ? err.message : 'ناموفق بود', 'error');
    } finally {
      setAutoRecBusy(false);
    }
  };

  const runVatReturn = async (postVoucher: boolean) => {
    setVatBusy(true);
    try {
      const res = await api.computeVatReturn({
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
        exempt_sales_irt: Number(toLatinDigits(vatExemptSales).replace(/,/g, '')) || 0,
        prior_credit_irt: Number(toLatinDigits(vatPriorCredit).replace(/,/g, '')) || 0,
        post_closing_voucher: postVoucher,
      });
      setVatRes(res);
      if (postVoucher && res.journal_entry_id) {
        pushToast('سند ارزش افزوده ثبت شد', 'سند بستن مالیات ارزش افزوده فصلی صادر شد', 'success');
        await refreshAll();
      }
    } catch (err) {
      pushToast('خطا در محاسبه VAT', err instanceof Error ? err.message : 'ناموفق بود', 'error');
    } finally {
      setVatBusy(false);
    }
  };

  // Manual Balanced Journal Modal
  const [journalModal, setJournalModal] = useState(false);
  const [jDesc, setJDesc] = useState('');
  const [jDate, setJDate] = useState('');
  const [jLines, setJLines] = useState([
    { gl_code: '1010', description: '', debit: '', credit: '' },
    { gl_code: '3100', description: '', debit: '', credit: '' },
  ]);

  useEffect(() => {
    Promise.all([
      api.getTrialBalance(),
      api.getIncomeStatement(fromDate || undefined, toDate || undefined),
      api.getBalanceSheet(),
      IS_PERSONAL_APP ? Promise.resolve([] as JournalEntry[]) : api.listJournalEntries(100),
      IS_PERSONAL_APP ? Promise.resolve([] as GlAccount[]) : api.listGlAccounts(),
      api.getLedgerIntegrity(),
      api.getForensicAudit(),
      api.listReconciliations(),
      IS_BUSINESS_APP || IS_CORPORATE_APP
        ? api.getCashFlowStatement(fromDate || undefined, toDate || undefined)
        : Promise.resolve(null),
      IS_BUSINESS_APP ? api.getIranianStandardsCompliance() : Promise.resolve(null),
    ])
      .then(([t, p, b, j, g, intg, fr, r, cflow, std]) => {
        setTb(t);
        setPnl(p);
        setBs(b);
        setJournals(j);
        setGlAccounts(g);
        setIntegrity(intg);
        setForensics(fr);
        setReconciliations(r);
        setCf(cflow);
        setIrStd(std);
      })
      .catch(() => {});
  }, [refreshTrigger, fromDate, toDate]);

  useEffect(() => {
    if (accounts.length > 0 && !recAccId) {
      setRecAccId(accounts[0].id);
    }
  }, [accounts, recAccId]);

  useEffect(() => {
    if (!recAccId) return;
    api
      .listTransactions({ account_id: recAccId, limit: 60 })
      .then((txs) => {
        setAccTxs(txs);
        const init: Record<string, boolean> = {};
        txs.forEach((t) => {
          if (t.is_reconciled) init[t.id] = true;
        });
        setSelectedTxIds(init);
      })
      .catch(() => {});
  }, [recAccId, refreshTrigger]);

  const activeRecAcc = accounts.find((a) => a.id === recAccId);
  const parsedStmt = Number(toLatinDigits(stmtBalance).replace(/,/g, ''));
  const hasStmtVal = stmtBalance.trim() !== '' && !Number.isNaN(parsedStmt);
  const recDiff = activeRecAcc && hasStmtVal ? parsedStmt - activeRecAcc.balance : 0;

  const handleReconcile = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!activeRecAcc || !hasStmtVal || reconciling) return;
    setReconciling(true);
    try {
      const checkedIds = Object.entries(selectedTxIds)
        .filter(([, v]) => v)
        .map(([k]) => k);
      const res = await api.reconcileAccount({
        account_id: activeRecAcc.id,
        statement_balance: parsedStmt,
        tx_ids: checkedIds,
        post_adjustment: postAdj,
        notes: recNotes.trim() || undefined,
      });
      pushToast(
        'مغایرت‌گیری بانکی ثبت شد',
        res.difference === 0
          ? `حساب «${activeRecAcc.name}» با اختلاف صفر تطبیق داده شد`
          : `اختلاف ثبت‌شده: ${fmtMoney(res.difference, activeRecAcc.currency, settings)}`,
        'success'
      );
      setStmtBalance('');
      setRecNotes('');
      setPostAdj(false);
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setReconciling(false);
    }
  };

  const handleToggleFiscalLock = async (unlock = false) => {
    setLockSaving(true);
    try {
      await api.setFiscalLockDate(unlock ? null : lockInput || new Date().toISOString().slice(0, 10));
      pushToast(
        unlock ? 'قفل دوره مالی باز شد' : 'قفل دوره مالی فعال شد',
        unlock ? 'ثبت و ویرایش اسناد قبلی مجاز شد' : 'اسناد قبل از تاریخ انتخابی در برابر تغییر محافظت می‌شوند',
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'خطا در تغییر قفل دوره', 'error');
    } finally {
      setLockSaving(false);
    }
  };

  const manualDebit = jLines.reduce((s, l) => s + (Number(toLatinDigits(l.debit).replace(/,/g, '')) || 0), 0);
  const manualCredit = jLines.reduce((s, l) => s + (Number(toLatinDigits(l.credit).replace(/,/g, '')) || 0), 0);
  const manualBalanced = manualDebit > 0 && Math.abs(manualDebit - manualCredit) < 1;

  const handleCreateManualJournal = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!manualBalanced || !jDesc.trim()) return;
    try {
      await api.createManualJournal({
        entry_date: jDate || undefined,
        description: jDesc.trim(),
        lines: jLines
          .map((l) => ({
            gl_code: l.gl_code,
            description: l.description.trim() || jDesc.trim(),
            debit_irt: Number(toLatinDigits(l.debit).replace(/,/g, '')) || 0,
            credit_irt: Number(toLatinDigits(l.credit).replace(/,/g, '')) || 0,
          }))
          .filter((l) => l.debit_irt > 0 || l.credit_irt > 0),
      });
      setJournalModal(false);
      setJDesc('');
      setJLines([
        { gl_code: '1010', description: '', debit: '', credit: '' },
        { gl_code: '3100', description: '', debit: '', credit: '' },
      ]);
      pushToast('سند حسابداری دستی ثبت شد', 'در دفتر روزنامه و تراز آزمایشی اعمال شد', 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت سند', err instanceof Error ? err.message : 'سند تراز نیست', 'error');
    }
  };

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Top Accounting Integrity & Period Lock Banner */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div className="flex items-center gap-3">
          <div
            className={`flex h-11 w-11 items-center justify-center rounded-2xl ${
              integrity?.overall_ok
                ? 'bg-emerald-500/15 text-emerald-400'
                : 'bg-amber-500/15 text-amber-400'
            }`}
          >
            <Scale className="h-5.5 w-5.5" />
          </div>
          <div>
            <div className="flex flex-wrap items-center gap-2">
              <h1 className="text-base font-black">
                {IS_PERSONAL_APP
                  ? 'تطبیق کارت بانکی و خلاصه دارایی‌های من'
                  : IS_CORPORATE_APP
                  ? 'دفتر کل رسمی دوطرفه و صورت‌های مالی (منطبق با استانداردهای ایران)'
                  : IS_BUSINESS_APP
                  ? 'حسابداری دوطرفه فروشگاه و صورت‌های مالی (استاندارد ۱، ۲ و ۸ ایران)'
                  : 'دفتر حسابداری دوطرفه و صورت‌های مالی'}
              </h1>
              {!IS_PERSONAL_APP && tb && (
                <span
                  className={`rounded-full px-2.5 py-0.5 text-[11px] font-bold ${
                    tb.is_balanced ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                  }`}
                >
                  {tb.is_balanced ? '✓ تراز ۱۰۰٪ دقیق (اختلاف: ۰)' : '⚠ نیاز به بررسی تراز'}
                </span>
              )}
              {integrity && (
                <span className="tnum rounded-full bg-indigo-500/15 px-2.5 py-0.5 text-[11px] font-bold text-indigo-400">
                  {IS_PERSONAL_APP ? 'سلامت حساب‌ها: ' : 'امتیاز ممیزی: '}
                  {fmtDigits(integrity.score, settings.persian_digits)}/۱۰۰
                </span>
              )}
            </div>
            <p className="mt-0.5 text-xs text-[var(--text-muted)]">
              {IS_PERSONAL_APP
                ? 'موجودی واقعی کارت‌های بانکی را با برنامه تطبیق دهید و نمای ساده دارایی و بدهی خود را ببینید.'
                : 'تمامی تراکنش‌ها، فاکتورها و اسناد به‌صورت خودکار سند دوطرفه تراز (بدهکار = بستانکار) ثبت می‌کنند.'}
            </p>
          </div>
        </div>

        <div className="no-print flex flex-wrap items-center gap-2">
          {!IS_PERSONAL_APP && (
            <button onClick={() => setJournalModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              ثبت سند دستی
            </button>
          )}
          <button onClick={() => window.print()} className="btn-ghost !py-2 !text-xs">
            <Printer className="h-4 w-4" />
            چاپ / PDF رسمی
          </button>
        </div>
      </div>

      {/* Navigation Tabs — Keep Nero Personal clean & jargon-free (no Trial Balance or Journal Entry clutter!) */}
      <div className="no-print flex flex-wrap gap-1.5 rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] p-1.5">
        {(IS_PERSONAL_APP
          ? [
              { id: 'reconcile' as const, label: 'تطبیق موجودی کارت و بانک', icon: CheckCircle2 },
              { id: 'statements' as const, label: 'دارایی، بدهی و خلاصه دخل‌وخرج', icon: FileSpreadsheet },
              { id: 'integrity' as const, label: 'سلامت دفتر و قفل تاریخ', icon: ShieldCheck },
            ]
          : [
              { id: 'statements' as const, label: IS_BUSINESS_APP || IS_CORPORATE_APP ? 'صورت‌های مالی (استاندارد ۱ و ۲)' : 'سود و زیان (P&L) و ترازنامه', icon: FileSpreadsheet },
              { id: 'reconcile' as const, label: 'مغایرت‌گیری بانکی', icon: CheckCircle2 },
              { id: 'trial' as const, label: 'تراز آزمایشی دوطرفه', icon: Scale },
              { id: 'journal' as const, label: 'دفتر روزنامه (اسناد)', icon: BookOpen },
              { id: 'integrity' as const, label: IS_BUSINESS_APP ? 'ممیزی، استانداردها و قفل دوره' : 'ممیزی سلامت و قفل دوره', icon: ShieldCheck },
            ]
        ).map((t) => {
          const Icon = t.icon;
          return (
            <button
              key={t.id}
              onClick={() => setTab(t.id)}
              className={`flex items-center gap-2 rounded-xl px-3.5 py-2 text-xs font-bold transition cursor-pointer ${
                tab === t.id
                  ? 'bg-indigo-500 text-white shadow-sm'
                  : 'text-[var(--text-secondary)] hover:bg-[var(--bg-surface-2)]'
              }`}
            >
              <Icon className="h-3.5 w-3.5" />
              {t.label}
            </button>
          );
        })}
      </div>

      {/* TAB 1: INCOME STATEMENT (P&L) + BALANCE SHEET */}
      {tab === 'statements' && (
        <div className="space-y-5">
          {/* Date filter */}
          <div className="no-print surface-card flex flex-wrap items-end gap-3 p-4">
            <div className="w-48">
              <label className="mb-1 block text-[11px] text-[var(--text-muted)]">از تاریخ شمسی (اختیاری)</label>
              <JalaliDatePicker value={fromDate} onChange={setFromDate} persianDigits={settings.persian_digits} placeholder="ابتدای ماه جاری" />
            </div>
            <div className="w-48">
              <label className="mb-1 block text-[11px] text-[var(--text-muted)]">تا تاریخ شمسی (اختیاری)</label>
              <JalaliDatePicker value={toDate} onChange={setToDate} persianDigits={settings.persian_digits} placeholder="پایان ماه جاری" />
            </div>
            {(fromDate || toDate) && (
              <button onClick={() => { setFromDate(''); setToDate(''); }} className="btn-ghost !py-2 !text-xs">
                بازگشت به ماه جاری
              </button>
            )}
          </div>

          <div className="grid grid-cols-1 gap-5 xl:grid-cols-2">
            {/* Official Income Statement (P&L) */}
            {pnl && (
              <div className="surface-card p-5 space-y-4">
                <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
                  <div>
                    <h2 className="text-sm font-black">صورت سود و زیان رسمی (Income Statement / P&L)</h2>
                    <div className="tnum mt-0.5 text-[11px] text-[var(--text-muted)]">
                      دوره {fmtDigits(pnl.from_jalali, settings.persian_digits)} تا {fmtDigits(pnl.to_jalali, settings.persian_digits)}
                    </div>
                  </div>
                  <span
                    className={`tnum rounded-xl px-3 py-1 text-xs font-black ${
                      pnl.net_profit_irt >= 0 ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                    }`}
                  >
                    حاشیه سود خالص: {fmtDigits(pnl.net_margin_percent, settings.persian_digits)}٪
                  </span>
                </div>

                <div className="space-y-2 text-xs">
                  <div className="flex justify-between py-1">
                    <span className="font-semibold text-[var(--text-secondary)]">درآمد / فروش ناخالص</span>
                    <span className="tnum font-bold text-emerald-400">{fmtMoney(pnl.gross_revenue_irt, 'IRT', settings)}</span>
                  </div>
                  {pnl.sales_discounts_irt > 0 && (
                    <div className="flex justify-between py-1 text-amber-400">
                      <span>کسر می‌شود: تخفیفات و برگشت از فروش</span>
                      <span className="tnum">({fmtMoney(pnl.sales_discounts_irt, 'IRT', settings)})</span>
                    </div>
                  )}
                  <div className="flex justify-between border-t border-[var(--border-subtle)] pt-1.5 font-bold">
                    <span>درآمد خالص دوره</span>
                    <span className="tnum">{fmtMoney(pnl.net_revenue_irt, 'IRT', settings)}</span>
                  </div>
                  {pnl.cogs_irt > 0 && (
                    <>
                      <div className="flex justify-between py-1 text-rose-400">
                        <span>کسر می‌شود: بهای تمام‌شده کالای فروش‌رفته (COGS)</span>
                        <span className="tnum">({fmtMoney(pnl.cogs_irt, 'IRT', settings)})</span>
                      </div>
                      <div className="flex justify-between rounded-xl bg-[var(--bg-surface-2)] px-3 py-2 font-extrabold">
                        <span>سود ناخالص ({fmtDigits(pnl.gross_margin_percent, settings.persian_digits)}٪)</span>
                        <span className="tnum text-indigo-400">{fmtMoney(pnl.gross_profit_irt, 'IRT', settings)}</span>
                      </div>
                    </>
                  )}
                  <div className="pt-2 text-[11px] font-bold text-[var(--text-muted)]">هزینه‌های عملیاتی و جاری:</div>
                  {pnl.expense_lines.slice(0, 8).map((l) => (
                    <div key={l.code} className="flex justify-between pr-3 text-[11px] text-[var(--text-secondary)]">
                      <span>• {l.label}</span>
                      <span className="tnum">{fmtMoney(l.amount_irt, 'IRT', settings)}</span>
                    </div>
                  ))}
                  <div className="flex justify-between border-t border-[var(--border-subtle)] pt-2 text-rose-400 font-bold">
                    <span>جمع هزینه‌های عملیاتی</span>
                    <span className="tnum">({fmtMoney(pnl.operating_expenses_irt, 'IRT', settings)})</span>
                  </div>
                  {(IS_CORPORATE_APP || (pnl.fx_gain_loss_irt ?? 0) !== 0 || (pnl.income_tax_expense_irt ?? 0) > 0) && (
                    <div className="space-y-1.5 border-t border-[var(--border-subtle)] pt-2">
                      <div className="flex justify-between font-bold text-[var(--text-secondary)]">
                        <span>سود (زیان) عملیاتی</span>
                        <span className="tnum">{fmtMoney(pnl.operating_profit_irt ?? pnl.net_profit_irt, 'IRT', settings, true)}</span>
                      </div>
                      {(pnl.fx_gain_loss_irt ?? 0) !== 0 && (
                        <div className="flex justify-between text-cyan-400">
                          <span>سود (زیان) تسعیر ارز (استاندارد ۱۶)</span>
                          <span className="tnum font-bold">{fmtMoney(pnl.fx_gain_loss_irt ?? 0, 'IRT', settings, true)}</span>
                        </div>
                      )}
                      {IS_CORPORATE_APP && (
                        <div className="flex justify-between text-[var(--text-secondary)]">
                          <span>سود قبل از مالیات (EBT)</span>
                          <span className="tnum font-bold">{fmtMoney(pnl.profit_before_tax_irt ?? pnl.net_profit_irt, 'IRT', settings, true)}</span>
                        </div>
                      )}
                      {(pnl.income_tax_expense_irt ?? 0) > 0 && (
                        <div className="flex justify-between text-amber-400">
                          <span>کسر می‌شود: هزینه مالیات بر درآمد (استاندارد ۳۵)</span>
                          <span className="tnum font-bold">({fmtMoney(pnl.income_tax_expense_irt ?? 0, 'IRT', settings)})</span>
                        </div>
                      )}
                    </div>
                  )}
                  <div
                    className={`mt-2 flex justify-between rounded-2xl border p-3.5 text-sm font-black ${
                      pnl.net_profit_irt >= 0
                        ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-400'
                        : 'border-rose-500/35 bg-rose-500/10 text-rose-400'
                    }`}
                  >
                    <span>سود (زیان) خالص دوره</span>
                    <span className="tnum">{fmtMoney(pnl.net_profit_irt, 'IRT', settings, true)}</span>
                  </div>
                  {IS_CORPORATE_APP && (
                    <div className="grid grid-cols-2 gap-2 pt-1 text-[11px]">
                      <div className="surface-inset flex justify-between px-3 py-2">
                        <span className="text-[var(--text-muted)]">اندوخته قانونی ۵٪ (ماده ۱۴۰):</span>
                        <span className="tnum font-bold text-cyan-400">
                          {fmtMoney(pnl.legal_reserve_estimate_irt ?? 0, 'IRT', settings)}
                        </span>
                      </div>
                      <div className="surface-inset flex justify-between px-3 py-2">
                        <span className="text-[var(--text-muted)]">سود هر سهم پایه (EPS — استاندارد ۳۰):</span>
                        <span className="tnum font-bold text-indigo-400">
                          {pnl.eps_irt != null ? `${fmtDigits(pnl.eps_irt, settings.persian_digits)} ت` : 'ثبت سرمایه لازم است'}
                        </span>
                      </div>
                    </div>
                  )}
                </div>

                {(pnl.vat_collected_irt > 0 || pnl.vat_paid_irt > 0 || IS_BUSINESS_APP || IS_CORPORATE_APP) && (
                  <div className="surface-inset p-3.5 text-xs space-y-2">
                    <div className="font-bold text-amber-500">خلاصه و تسهیم مالیات بر ارزش افزوده (ماده ۸ قانون ۱۴۰۰)</div>
                    <div className="flex justify-between">
                      <span className="text-[var(--text-secondary)]">ارزش افزوده فروش (وصول‌شده):</span>
                      <span className="tnum font-bold">{fmtMoney(pnl.vat_collected_irt, 'IRT', settings)}</span>
                    </div>
                    <div className="flex justify-between">
                      <span className="text-[var(--text-secondary)]">اعتبار ارزش افزوده خریدها:</span>
                      <span className="tnum font-bold">{fmtMoney(pnl.vat_paid_irt, 'IRT', settings)}</span>
                    </div>
                    <div className="flex justify-between border-t border-[var(--border-subtle)] pt-1 font-extrabold">
                      <span>خالص ارزش افزوده پرداختنی:</span>
                      <span className="tnum text-amber-500">{fmtMoney(pnl.net_vat_payable_irt, 'IRT', settings)}</span>
                    </div>

                    {(IS_BUSINESS_APP || IS_CORPORATE_APP) && (
                      <div className="border-t border-[var(--border-subtle)] pt-2.5 space-y-2">
                        <div className="grid grid-cols-2 gap-2">
                          <input
                            value={vatExemptSales}
                            onChange={(e) => setVatExemptSales(e.target.value)}
                            placeholder="فروش معاف دوره (تومان)"
                            className="input-field !py-1.5 !text-[11px] tnum"
                            dir="ltr"
                          />
                          <input
                            value={vatPriorCredit}
                            onChange={(e) => setVatPriorCredit(e.target.value)}
                            placeholder="بستانکاری دوره قبل (تومان)"
                            className="input-field !py-1.5 !text-[11px] tnum"
                            dir="ltr"
                          />
                        </div>
                        <div className="flex flex-wrap gap-2">
                          <button type="button" disabled={vatBusy} onClick={() => runVatReturn(false)} className="btn-ghost !py-1 !text-[11px]">
                            محاسبه تسهیم فصلی
                          </button>
                          <button type="button" disabled={vatBusy} onClick={() => runVatReturn(true)} className="btn-primary !py-1 !text-[11px]">
                            صدور سند بستن ارزش افزوده
                          </button>
                        </div>
                        {vatRes && (
                          <div className="rounded-lg bg-[var(--bg-surface)] p-2.5 text-[11px] space-y-1 border border-[var(--border-subtle)]">
                            <div className="flex justify-between">
                              <span>نسبت اعتبار قابل کسر (تسهیم):</span>
                              <b className="tnum">{fmtDigits(vatRes.deductible_ratio_pct, settings.persian_digits)}٪</b>
                            </div>
                            <div className="flex justify-between">
                              <span>ارزش افزوده قابل تهاتر / غیرقابل تهاتر:</span>
                              <b className="tnum">
                                {fmtMoney(vatRes.deductible_input_vat_irt, 'IRT', settings)} / {fmtMoney(vatRes.non_deductible_input_vat_irt, 'IRT', settings)}
                              </b>
                            </div>
                            <div className="flex justify-between font-bold text-amber-500">
                              <span>مبلغ نهایی قابل پرداخت به سازمان امور مالیاتی:</span>
                              <span className="tnum">{fmtMoney(vatRes.net_vat_payable_irt, 'IRT', settings)}</span>
                            </div>
                          </div>
                        )}
                      </div>
                    )}
                  </div>
                )}
              </div>
            )}

            {/* Official Balance Sheet */}
            {bs && (
              <div className="surface-card p-5 space-y-4">
                <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
                  <div>
                    <h2 className="text-sm font-black">ترازنامه رسمی (Balance Sheet)</h2>
                    <div className="tnum mt-0.5 text-[11px] text-[var(--text-muted)]">
                      به تاریخ {fmtDigits(bs.as_of_jalali, settings.persian_digits)}
                    </div>
                  </div>
                  <span className="rounded-xl bg-emerald-500/15 px-3 py-1 text-[11px] font-bold text-emerald-400">
                    {bs.equation_balanced ? '✓ دارایی = بدهی + حقوق مالکانه' : 'بررسی شود'}
                  </span>
                </div>

                <div className="space-y-4 text-xs">
                  <div className="space-y-2">
                    <div className="flex items-center justify-between">
                      <div className="font-bold text-emerald-400">
                        {IS_PERSONAL_APP ? 'دارایی‌های من' : 'دارایی‌ها (جاری و غیرجاری — استاندارد ۱)'}
                      </div>
                      {!IS_PERSONAL_APP && (bs.non_current_assets_irt ?? 0) > 0 && (
                        <span className="tnum text-[10px] text-[var(--text-muted)]">
                          جاری: {fmtMoney(bs.current_assets_irt ?? bs.total_assets_irt, 'IRT', settings)} | غیرجاری: {fmtMoney(bs.non_current_assets_irt ?? 0, 'IRT', settings)}
                        </span>
                      )}
                    </div>
                    {bs.asset_lines.map((l) => (
                      <div key={l.code} className="flex justify-between pr-2">
                        <span className="text-[var(--text-secondary)]">
                          {!IS_PERSONAL_APP && (
                            <span className="font-mono text-[10px] text-[var(--text-muted)] ml-1.5">{l.code}</span>
                          )}
                          {l.label}
                        </span>
                        <span className="tnum font-bold">{fmtMoney(l.amount_irt, 'IRT', settings)}</span>
                      </div>
                    ))}
                    <div className="flex justify-between rounded-xl bg-emerald-500/10 px-3 py-2 font-black text-emerald-400">
                      <span>جمع کل دارایی‌ها</span>
                      <span className="tnum">{fmtMoney(bs.total_assets_irt, 'IRT', settings)}</span>
                    </div>
                  </div>

                  <div className="space-y-2">
                    <div className="flex items-center justify-between">
                      <div className="font-bold text-rose-400">
                        {IS_PERSONAL_APP ? 'بدهی‌ها و چک‌های پرداختنی' : 'بدهی‌ها و تعهدات (جاری و غیرجاری)'}
                      </div>
                      {!IS_PERSONAL_APP && (bs.non_current_liabilities_irt ?? 0) > 0 && (
                        <span className="tnum text-[10px] text-[var(--text-muted)]">
                          جاری: {fmtMoney(bs.current_liabilities_irt ?? bs.total_liabilities_irt, 'IRT', settings)} | غیرجاری: {fmtMoney(bs.non_current_liabilities_irt ?? 0, 'IRT', settings)}
                        </span>
                      )}
                    </div>
                    {bs.liability_lines.length === 0 ? (
                      <div className="text-[11px] text-[var(--text-muted)] pr-2">بدهی یا چک پرداختنی بازی وجود ندارد.</div>
                    ) : (
                      bs.liability_lines.map((l) => (
                        <div key={l.code} className="flex justify-between pr-2">
                          <span className="text-[var(--text-secondary)]">
                            {!IS_PERSONAL_APP && (
                              <span className="font-mono text-[10px] text-[var(--text-muted)] ml-1.5">{l.code}</span>
                            )}
                            {l.label}
                          </span>
                          <span className="tnum font-bold text-rose-400">{fmtMoney(l.amount_irt, 'IRT', settings)}</span>
                        </div>
                      ))
                    )}
                    <div className="flex justify-between rounded-xl bg-rose-500/10 px-3 py-2 font-black text-rose-400">
                      <span>جمع کل بدهی‌ها</span>
                      <span className="tnum">{fmtMoney(bs.total_liabilities_irt, 'IRT', settings)}</span>
                    </div>
                  </div>

                  {IS_CORPORATE_APP && ((bs.paid_in_capital_irt ?? 0) > 0 || (bs.legal_reserve_irt ?? 0) > 0) && (
                    <div className="surface-inset p-3 space-y-1 text-[11px]">
                      <div className="font-bold text-cyan-400">تفکیک حقوق مالکانه (استاندارد ۱ و ماده ۱۴۰ قانون تجارت)</div>
                      <div className="flex justify-between">
                        <span className="text-[var(--text-secondary)]">سرمایه ثبت‌شده (۳۱۰۰):</span>
                        <span className="tnum font-bold">{fmtMoney(bs.paid_in_capital_irt ?? 0, 'IRT', settings)}</span>
                      </div>
                      <div className="flex justify-between">
                        <span className="text-[var(--text-secondary)]">اندوخته قانونی (۳۱۵۰):</span>
                        <span className="tnum font-bold text-emerald-400">{fmtMoney(bs.legal_reserve_irt ?? 0, 'IRT', settings)}</span>
                      </div>
                      <div className="flex justify-between">
                        <span className="text-[var(--text-secondary)]">سود (زیان) انباشته ثبت‌شده (۳۲۰۰):</span>
                        <span className="tnum font-bold">{fmtMoney(bs.retained_earnings_irt ?? 0, 'IRT', settings, true)}</span>
                      </div>
                    </div>
                  )}

                  <div className="flex justify-between rounded-2xl border border-indigo-500/35 bg-indigo-500/10 p-3.5 text-sm font-black text-indigo-400">
                    <span>{IS_PERSONAL_APP ? 'ثروت خالص من (دارایی منهای بدهی)' : 'حقوق مالکانه / دارایی خالص (Equity)'}</span>
                    <span className="tnum">{fmtMoney(bs.net_equity_irt, 'IRT', settings)}</span>
                  </div>
                </div>
              </div>
            )}
          </div>

          {/* Standard 2 (Revised 1397) 3-Section Cash Flow Statement for Business & Corporate */}
          {(IS_BUSINESS_APP || IS_CORPORATE_APP) && cf && (
            <div className="surface-card p-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-3">
                <div>
                  <h2 className="text-sm font-black">صورت جریان‌های نقدی (استاندارد حسابداری شماره ۲ — تجدیدنظرشده ۱۳۹۷)</h2>
                  <div className="tnum mt-0.5 text-[11px] text-[var(--text-muted)]">
                    دوره {fmtDigits(cf.from_jalali, settings.persian_digits)} تا {fmtDigits(cf.to_jalali, settings.persian_digits)} — طبقه‌بندی سه‌بخشی استاندارد
                  </div>
                </div>
                <span className="tnum rounded-xl bg-cyan-500/15 px-3 py-1 text-xs font-black text-cyan-400">
                  مانده نقد پایان دوره: {fmtMoney(cf.ending_cash_and_banks_irt, 'IRT', settings)}
                </span>
              </div>
              <div className="grid grid-cols-1 gap-3 md:grid-cols-3 text-xs">
                <div className="surface-inset p-3.5 space-y-1">
                  <div className="font-bold text-emerald-400">۱. فعالیت‌های عملیاتی</div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">ورودی:</span><span className="tnum text-emerald-400">{fmtMoney(cf.operating_inflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">خروجی:</span><span className="tnum text-rose-400">{fmtMoney(cf.operating_outflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between border-t border-[var(--border-subtle)] pt-1 font-black"><span>خالص عملیاتی:</span><span className="tnum">{fmtMoney(cf.net_operating_irt, 'IRT', settings, true)}</span></div>
                </div>
                <div className="surface-inset p-3.5 space-y-1">
                  <div className="font-bold text-amber-400">۲. فعالیت‌های سرمایه‌گذاری</div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">ورودی:</span><span className="tnum text-emerald-400">{fmtMoney(cf.investing_inflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">خروجی:</span><span className="tnum text-rose-400">{fmtMoney(cf.investing_outflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between border-t border-[var(--border-subtle)] pt-1 font-black"><span>خالص سرمایه‌گذاری:</span><span className="tnum">{fmtMoney(cf.net_investing_irt, 'IRT', settings, true)}</span></div>
                </div>
                <div className="surface-inset p-3.5 space-y-1">
                  <div className="font-bold text-indigo-400">۳. فعالیت‌های تأمین مالی</div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">ورودی:</span><span className="tnum text-emerald-400">{fmtMoney(cf.financing_inflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between text-[11px]"><span className="text-[var(--text-muted)]">خروجی:</span><span className="tnum text-rose-400">{fmtMoney(cf.financing_outflow_irt, 'IRT', settings)}</span></div>
                  <div className="flex justify-between border-t border-[var(--border-subtle)] pt-1 font-black"><span>خالص تأمین مالی:</span><span className="tnum">{fmtMoney(cf.net_financing_irt, 'IRT', settings, true)}</span></div>
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* TAB 2: BANK RECONCILIATION */}
      {tab === 'reconcile' && (
        <div className="grid grid-cols-1 gap-5 xl:grid-cols-12">
          <div className="surface-card p-5 space-y-4 xl:col-span-5">
            <div>
              <h2 className="text-sm font-black">مغایرت‌گیری و تطبیق موجودی بانکی</h2>
              <p className="mt-0.5 text-xs text-[var(--text-muted)]">
                موجودی واقعی پیامک یا همراه بانک را وارد کنید تا دقیقاً با دفتر مقایسه و تطبیق شود.
              </p>
            </div>
            <form onSubmit={handleReconcile} className="space-y-3">
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">انتخاب حساب / کارت بانکی</label>
                <select value={recAccId} onChange={(e) => setRecAccId(e.target.value)} className="input-field">
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name} ({a.currency})
                    </option>
                  ))}
                </select>
              </div>
              {activeRecAcc && (
                <div className="surface-inset flex items-center justify-between p-3 text-xs">
                  <span className="text-[var(--text-muted)]">موجودی فعلی در دفتر برنامه:</span>
                  <span className="tnum font-black text-indigo-400">
                    {fmtMoney(activeRecAcc.balance, activeRecAcc.currency, settings)}
                  </span>
                </div>
              )}
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">
                  موجودی واقعی طبق صورتحساب بانک ({activeRecAcc?.currency ?? 'IRT'})
                </label>
                <input
                  required
                  value={stmtBalance}
                  onChange={(e) => setStmtBalance(e.target.value)}
                  placeholder="مبلغ دقیق موجودی بانک..."
                  className="input-field tnum font-bold"
                  dir="ltr"
                />
              </div>

              {hasStmtVal && activeRecAcc && (
                <div
                  className={`rounded-xl border p-3 text-xs font-bold flex items-center justify-between ${
                    Math.abs(recDiff) < 0.01
                      ? 'border-emerald-500/35 bg-emerald-500/10 text-emerald-400'
                      : 'border-amber-500/35 bg-amber-500/10 text-amber-400'
                  }`}
                >
                  <span>{Math.abs(recDiff) < 0.01 ? '✓ کاملاً منطبق (صفر اختلاف!)' : 'اختلاف مغایرت بانکی:'}</span>
                  <span className="tnum">{fmtMoney(recDiff, activeRecAcc.currency, settings, true)}</span>
                </div>
              )}

              {hasStmtVal && Math.abs(recDiff) >= 0.01 && (
                <label className="flex items-start gap-2 rounded-xl bg-[var(--bg-surface-2)] p-3 text-xs cursor-pointer">
                  <input
                    type="checkbox"
                    checked={postAdj}
                    onChange={(e) => setPostAdj(e.target.checked)}
                    className="mt-0.5 accent-indigo-500"
                  />
                  <span>ثبت خودکار تراکنش و سند «تعدیل مغایرت بانکی» برای صفر کردن اختلاف موجودی</span>
                </label>
              )}

              <input
                value={recNotes}
                onChange={(e) => setRecNotes(e.target.value)}
                placeholder="یادداشت (مثلاً تطبیق با صورتحساب پایان ماه)"
                className="input-field text-xs"
              />
              <button type="submit" disabled={reconciling || !hasStmtVal} className="btn-primary w-full justify-center">
                <CheckCircle2 className="h-4 w-4" />
                {reconciling ? 'در حال ثبت تطبیق...' : 'ثبت تطبیق و مغایرت‌گیری'}
              </button>
            </form>

            {reconciliations.length > 0 && (
              <div className="border-t border-[var(--border-subtle)] pt-3 space-y-2">
                <div className="text-xs font-bold">تاریخچه تطبیق‌های اخیر</div>
                {reconciliations.slice(0, 4).map((r) => (
                  <div key={r.id} className="surface-inset flex items-center justify-between p-2.5 text-[11px]">
                    <div>
                      <div className="font-bold">{r.account_name}</div>
                      <div className="tnum text-[var(--text-muted)]">{fmtDigits(r.jalali_date, settings.persian_digits)}</div>
                    </div>
                    <span className={`tnum font-bold ${Math.abs(r.difference) < 0.01 ? 'text-emerald-400' : 'text-amber-400'}`}>
                      اختلاف: {fmtMoney(r.difference, 'IRT', settings)}
                    </span>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Checkable Transactions List for Selected Account */}
          <div className="surface-card p-5 space-y-3 xl:col-span-7">
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold">تراکنش‌های این حساب (تیک بزنید تا تطبیق شوند)</h3>
              <span className="tnum text-[11px] text-[var(--text-muted)]">
                تطبیق‌شده: {fmtDigits(Object.values(selectedTxIds).filter(Boolean).length, settings.persian_digits)} از{' '}
                {fmtDigits(accTxs.length, settings.persian_digits)}
              </span>
            </div>
            <div className="max-h-[460px] space-y-1.5 overflow-y-auto">
              {accTxs.map((t) => {
                const checked = !!selectedTxIds[t.id];
                return (
                  <label
                    key={t.id}
                    className={`flex cursor-pointer items-center justify-between gap-3 rounded-xl border px-3 py-2 text-xs transition ${
                      checked
                        ? 'border-emerald-500/30 bg-emerald-500/[0.06]'
                        : 'border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/40 hover:bg-[var(--bg-surface-2)]'
                    }`}
                  >
                    <div className="flex items-center gap-2.5 min-w-0">
                      <input
                        type="checkbox"
                        checked={checked}
                        onChange={async (e) => {
                          const v = e.target.checked;
                          setSelectedTxIds((prev) => ({ ...prev, [t.id]: v }));
                          await api.toggleTxReconciled(t.id, v);
                        }}
                        className="accent-emerald-500"
                      />
                      <div className="min-w-0">
                        <div className="truncate font-semibold">{t.title}</div>
                        <div className="tnum text-[10px] text-[var(--text-muted)]">
                          {fmtDigits(t.jalali_date, settings.persian_digits)} • {t.category_name ?? 'انتقال'}
                        </div>
                      </div>
                    </div>
                    <span
                      className={`tnum shrink-0 font-bold ${
                        t.kind === 'income' ? 'text-emerald-400' : t.kind === 'expense' ? 'text-rose-400' : 'text-indigo-400'
                      }`}
                    >
                      {t.kind === 'income' ? '+' : t.kind === 'expense' ? '-' : ''}
                      {fmtMoney(t.amount, t.currency, settings)}
                    </span>
                  </label>
                );
              })}
            </div>
          </div>

          {/* v4.0 Automatic CSV + Shaparak 1-to-N Bank Reconciliation */}
          <div className="surface-card p-5 space-y-4 xl:col-span-12">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div>
                <h3 className="text-sm font-black">مغایرت‌گیری خودکار صورتحساب بانکی (CSV + تطبیق شاپرک ۱ به N)</h3>
                <p className="text-xs text-[var(--text-muted)]">
                  ردیف‌های اکسل/CSV بانک را بچسبانید تا تطبیق خودکار (دقیق، کارمزد تا ۵٬۰۰۰ تومان و واریز تجمیعی شاپرک) و اثبات مغایرت بانکی محاسبه شود.
                </p>
              </div>
              <button
                type="button"
                onClick={() =>
                  setAutoCsv('تاریخ,شرح,واریز,برداشت\n1405/09/25,تسویه شاپرک پوز,20000000,0\n1405/09/26,کارمزد خدمات بانکی,0,4000')
                }
                className="btn-ghost !py-1.5 !text-xs"
              >
                درج نمونه CSV
              </button>
            </div>
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-12">
              <div className="space-y-2.5 lg:col-span-6">
                <textarea
                  value={autoCsv}
                  onChange={(e) => setAutoCsv(e.target.value)}
                  rows={4}
                  placeholder="تاریخ,شرح,واریز,برداشت (یا ستون Amount و Direction)"
                  className="input-field font-mono text-xs"
                  dir="ltr"
                />
                <div className="flex flex-wrap items-center gap-3">
                  <input
                    value={autoStmtEndBal}
                    onChange={(e) => setAutoStmtEndBal(e.target.value)}
                    placeholder="مانده پایان‌دوره صورتحساب (اختیاری)"
                    className="input-field !w-60 !py-1.5 !text-xs tnum"
                    dir="ltr"
                  />
                  <label className="flex items-center gap-1.5 text-xs cursor-pointer">
                    <input type="checkbox" checked={autoMark} onChange={(e) => setAutoMark(e.target.checked)} />
                    <span>تیک‌زدن خودکار تراکنش‌های منطبق</span>
                  </label>
                  <button type="button" disabled={autoRecBusy} onClick={runAutoReconcile} className="btn-primary !py-1.5 !text-xs">
                    {autoRecBusy ? 'در حال تطبیق...' : 'اجرای تطبیق خودکار'}
                  </button>
                </div>
              </div>
              <div className="lg:col-span-6">
                {autoRecRes ? (
                  <div className="surface-inset p-4 space-y-2 text-xs">
                    <div className="flex items-center justify-between font-bold">
                      <span>نتیجه مغایرت‌گیری خودکار ({autoRecRes.account_name})</span>
                      <span className={autoRecRes.proof_balanced ? 'text-emerald-500' : 'text-amber-500'}>
                        {autoRecRes.proof_balanced ? '✓ صورت مغایرت تراز است' : 'اختلاف نیاز به بررسی'}
                      </span>
                    </div>
                    <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 pt-1">
                      <div>ردیف تطبیق‌شده: <b className="tnum">{fmtDigits(autoRecRes.matched_count, settings.persian_digits)}</b></div>
                      <div>تیک‌خورده جدید: <b className="tnum">{fmtDigits(autoRecRes.marked_reconciled_count, settings.persian_digits)}</b></div>
                      <div>ثبت‌نشده بانک: <b className="tnum">{fmtDigits(autoRecRes.unmatched_bank_items.length, settings.persian_digits)}</b></div>
                      <div>وجوه بین‌راهی: <b className="tnum">{fmtMoney(autoRecRes.deposits_in_transit_irt, 'IRT', settings)}</b></div>
                      <div>پرداخت‌های در جریان: <b className="tnum">{fmtMoney(autoRecRes.outstanding_payments_irt, 'IRT', settings)}</b></div>
                      <div>مانده تعدیل‌شده: <b className="tnum">{fmtMoney(autoRecRes.adjusted_book_balance_irt, 'IRT', settings)}</b></div>
                    </div>
                  </div>
                ) : (
                  <div className="surface-inset flex h-full min-h-[116px] items-center justify-center p-4 text-xs text-[var(--text-muted)]">
                    خروجی تطبیق ۱ به ۱، کارمزد و واریز تجمیعی شاپرک اینجا نمایش داده می‌شود.
                  </div>
                )}
              </div>
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: DOUBLE-ENTRY TRIAL BALANCE */}
      {tab === 'trial' && tb && (
        <div className="surface-card overflow-hidden">
          <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] p-4">
            <div>
              <h2 className="text-sm font-black">تراز آزمایشی چهارستونی (Trial Balance)</h2>
              <p className="tnum text-[11px] text-[var(--text-muted)]">
                به تاریخ {fmtDigits(tb.as_of_jalali, settings.persian_digits)} • بر اساس {fmtDigits(tb.entry_count, settings.persian_digits)} سند دوطرفه
              </p>
            </div>
            <div
              className={`rounded-xl px-3 py-1.5 text-xs font-black ${
                tb.is_balanced ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
              }`}
            >
              {tb.is_balanced
                ? '✓ تراز آزمایشی ۱۰۰٪ متوازن است (بدهکار = بستانکار)'
                : `⚠ اختلاف تراز: ${fmtMoney(tb.difference_irt, 'IRT', settings)}`}
            </div>
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-right text-xs">
              <thead className="bg-[var(--bg-surface-2)]/70 text-[11px] text-[var(--text-muted)]">
                <tr>
                  <th className="px-4 py-3">کد معین</th>
                  <th className="px-4 py-3">سرفصل حساب کل</th>
                  <th className="px-4 py-3">گردش بدهکار</th>
                  <th className="px-4 py-3">گردش بستانکار</th>
                  <th className="px-4 py-3">مانده بدهکار</th>
                  <th className="px-4 py-3">مانده بستانکار</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {tb.rows.map((r) => (
                  <tr key={r.gl_code} className="hover:bg-[var(--bg-surface-2)]/35">
                    <td className="px-4 py-3 font-mono font-bold text-indigo-400">{r.gl_code}</td>
                    <td className="px-4 py-3 font-semibold">{r.gl_name}</td>
                    <td className="tnum px-4 py-3">{fmtMoney(r.total_debit_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3">{fmtMoney(r.total_credit_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3 font-bold text-emerald-400">
                      {r.ending_debit_irt > 0 ? fmtMoney(r.ending_debit_irt, 'IRT', settings) : '—'}
                    </td>
                    <td className="tnum px-4 py-3 font-bold text-amber-400">
                      {r.ending_credit_irt > 0 ? fmtMoney(r.ending_credit_irt, 'IRT', settings) : '—'}
                    </td>
                  </tr>
                ))}
              </tbody>
              <tfoot className="border-t-2 border-[var(--border-strong)] bg-[var(--bg-surface-2)] font-black">
                <tr>
                  <td colSpan={2} className="px-4 py-3">جمع کل ستون‌ها</td>
                  <td className="tnum px-4 py-3 text-emerald-400">{fmtMoney(tb.total_debit_irt, 'IRT', settings)}</td>
                  <td className="tnum px-4 py-3 text-emerald-400">{fmtMoney(tb.total_credit_irt, 'IRT', settings)}</td>
                  <td colSpan={2} className="px-4 py-3 text-left text-emerald-400">
                    اختلاف: {fmtMoney(tb.difference_irt, 'IRT', settings)}
                  </td>
                </tr>
              </tfoot>
            </table>
          </div>
        </div>
      )}

      {/* TAB 4: GENERAL JOURNAL */}
      {tab === 'journal' && (
        <div className="space-y-3">
          {journals.map((j) => (
            <div key={j.id} className="surface-card p-4 space-y-2.5">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-[var(--border-subtle)] pb-2">
                <div className="flex items-center gap-2">
                  <span className="tnum rounded-lg bg-indigo-500/15 px-2.5 py-0.5 font-mono text-xs font-bold text-indigo-400">
                    سند #{fmtDigits(j.entry_number, settings.persian_digits)}
                  </span>
                  <span className="text-xs font-bold">{j.description}</span>
                </div>
                <div className="flex items-center gap-3 text-[11px] text-[var(--text-muted)]">
                  <span className="tnum">{fmtDigits(j.jalali_date, settings.persian_digits)}</span>
                  <span>ثبت: {j.actor_name}</span>
                  <span className="rounded-full bg-emerald-500/15 px-2 py-0.5 text-[10px] font-bold text-emerald-400">
                    {j.is_balanced ? 'تراز' : 'ناتراز'}
                  </span>
                </div>
              </div>
              <table className="w-full text-right text-xs">
                <thead className="text-[10px] text-[var(--text-muted)]">
                  <tr>
                    <th className="py-1">کد</th>
                    <th className="py-1">حساب معین / شرح ردیف</th>
                    <th className="py-1 w-36">بدهکار</th>
                    <th className="py-1 w-36">بستانکار</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]/50">
                  {j.lines.map((ln) => (
                    <tr key={ln.id}>
                      <td className="py-1.5 font-mono text-[11px] text-indigo-400">{ln.gl_code}</td>
                      <td className="py-1.5">
                        <span className="font-semibold">{ln.gl_name}</span>
                        {ln.description && <span className="mr-2 text-[11px] text-[var(--text-muted)]">— {ln.description}</span>}
                      </td>
                      <td className="tnum py-1.5 font-bold text-emerald-400">
                        {ln.debit_irt > 0 ? fmtMoney(ln.debit_irt, 'IRT', settings) : '—'}
                      </td>
                      <td className="tnum py-1.5 font-bold text-amber-400">
                        {ln.credit_irt > 0 ? fmtMoney(ln.credit_irt, 'IRT', settings) : '—'}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          ))}
        </div>
      )}

      {/* TAB 5: INTEGRITY AUDIT & FISCAL PERIOD LOCK */}
      {tab === 'integrity' && integrity && (
        <div className="grid grid-cols-1 gap-5 xl:grid-cols-12">
          <div className="surface-card p-5 space-y-3 xl:col-span-7">
            <h2 className="text-sm font-black">گزارش ممیزی خودکار سلامت و دقت دفتر حسابداری</h2>
            <div className="space-y-2.5">
              {integrity.checks.map((c) => (
                <div
                  key={c.code}
                  className={`flex items-start gap-3 rounded-xl border p-3.5 text-xs ${
                    c.passed
                      ? 'border-emerald-500/25 bg-emerald-500/[0.06]'
                      : 'border-amber-500/35 bg-amber-500/[0.08]'
                  }`}
                >
                  {c.passed ? (
                    <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0 text-emerald-400" />
                  ) : (
                    <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-400" />
                  )}
                  <div>
                    <div className="font-bold">{c.title}</div>
                    <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">{c.detail}</div>
                  </div>
                </div>
              ))}
            </div>

            {/* Compact Iranian Commercial Standards Strip ONLY for Nero Business (zero bloat!) */}
            {IS_BUSINESS_APP && irStd && (
              <div className="mt-4 border-t border-[var(--border-subtle)] pt-4 space-y-2.5">
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <div className="text-xs font-black text-amber-400">
                      انطباق با استانداردهای کلیدی بازرگانی ایران ({fmtDigits(irStd.compliance_percent, settings.persian_digits)}٪)
                    </div>
                    <div className="text-[11px] text-[var(--text-muted)]">{irStd.effective_note_fa}</div>
                  </div>
                  {irStd.quick_actions.estimated_lcnrv_writedown_irt > 1 && (
                    <button
                      onClick={async () => {
                        try {
                          await api.postInventoryLcnrv();
                          pushToast('تعدیل استاندارد ۸ ثبت شد', 'ذخیره کاهش ارزش موجودی در دفتر کل اعمال شد', 'success');
                          await refreshAll();
                        } catch (err) {
                          pushToast('خطا', err instanceof Error ? err.message : 'ناموفق', 'error');
                        }
                      }}
                      className="btn-primary !py-1.5 !text-[11px]"
                    >
                      ثبت ذخیره کاهش ارزش انبار (استاندارد ۸)
                    </button>
                  )}
                </div>
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  {irStd.standards.map((s) => (
                    <div key={s.number} className="surface-inset p-2.5 text-[11px]">
                      <div className="flex items-center justify-between gap-2">
                        <span className="font-bold">
                          استاندارد {fmtDigits(s.number, settings.persian_digits)} — {s.title_fa}
                        </span>
                        <span
                          className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-bold ${
                            s.status === 'compliant'
                              ? 'bg-emerald-500/15 text-emerald-400'
                              : 'bg-amber-500/15 text-amber-400'
                          }`}
                        >
                          {s.status === 'compliant' ? 'منطبق' : 'توصیه'}
                        </span>
                      </div>
                      <div className="mt-1 text-[10px] text-[var(--text-muted)]">{s.detail_fa}</div>
                    </div>
                  ))}
                </div>
              </div>
            )}
          </div>

          <div className="surface-card p-5 space-y-4 xl:col-span-5">
            <div className="flex items-center gap-2.5">
              <div className="flex h-10 w-10 items-center justify-center rounded-xl bg-amber-500/15 text-amber-400">
                {integrity.fiscal_lock_date ? <Lock className="h-5 w-5" /> : <Unlock className="h-5 w-5" />}
              </div>
              <div>
                <h2 className="text-sm font-black">قفل دوره مالی (بستن حساب‌ها)</h2>
                <p className="text-[11px] text-[var(--text-muted)]">
                  با فعال کردن قفل، هیچ کاربر یا ایجنت خارجی نمی‌تواند اسناد قبل از تاریخ قفل را تغییر دهد یا حذف کند.
                </p>
              </div>
            </div>

            {integrity.fiscal_lock_jalali ? (
              <div className="rounded-xl border border-amber-500/35 bg-amber-500/10 p-3.5 text-xs">
                <div className="font-bold text-amber-400">
                  🔒 دوره مالی تا تاریخ {fmtDigits(integrity.fiscal_lock_jalali, settings.persian_digits)} قفل است
                </div>
                <button
                  disabled={lockSaving}
                  onClick={() => handleToggleFiscalLock(true)}
                  className="btn-ghost mt-3 !py-1.5 !text-xs text-amber-300"
                >
                  <Unlock className="h-3.5 w-3.5" />
                  باز کردن قفل دوره مالی
                </button>
              </div>
            ) : (
              <div className="space-y-3">
                <JalaliDatePicker
                  value={lockInput}
                  onChange={setLockInput}
                  persianDigits={settings.persian_digits}
                  placeholder="قفل اسناد تا تاریخ شمسی..."
                />
                <button
                  disabled={lockSaving}
                  onClick={() => handleToggleFiscalLock(false)}
                  className="btn-primary w-full justify-center !text-xs"
                >
                  <Lock className="h-4 w-4" />
                  فعال‌سازی قفل دوره مالی
                </button>
              </div>
            )}
          </div>

          {/* v4.1.0 Forensic Audit, Benford's Law & Institutional Financial Ratios (Pure Algorithm) */}
          {forensics && (
            <div className="surface-card p-5 space-y-5 xl:col-span-12">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h2 className="text-sm font-black">
                    ممیزی جنایی و نسبت‌های مالی (الگوریتم دقیق آفلاین — بنفورد، Z-Score و کشف تکرار)
                  </h2>
                  <p className="text-[11px] text-[var(--text-muted)]">
                    تحلیل {fmtDigits(forensics.transactions_analyzed, settings.persian_digits)} تراکنش تا تاریخ {fmtDigits(forensics.audited_at_jalali, settings.persian_digits)} — بدون نیاز به هوش مصنوعی
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <span className="rounded-xl border border-indigo-500/35 bg-indigo-500/15 px-3 py-1.5 text-xs font-black text-indigo-300 tnum">
                    امتیاز سلامت: {fmtDigits(forensics.score, settings.persian_digits)} / ۱۰۰
                  </span>
                  <span
                    className={`rounded-xl px-3 py-1.5 text-xs font-black ${
                      forensics.grade.startsWith('A')
                        ? 'bg-emerald-500/20 text-emerald-400'
                        : forensics.grade === 'B'
                        ? 'bg-amber-500/20 text-amber-400'
                        : 'bg-rose-500/20 text-rose-400'
                    }`}
                    dir="ltr"
                  >
                    Grade {forensics.grade}
                  </span>
                </div>
              </div>

              {/* Financial Ratios Grid */}
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-3 lg:grid-cols-6">
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">نسبت جاری (Current)</div>
                  <div className="tnum mt-1 text-base font-black text-emerald-400" dir="ltr">
                    {forensics.ratios.current_ratio != null ? forensics.ratios.current_ratio.toFixed(2) : '—'}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">نسبت نقدی (Cash)</div>
                  <div className="tnum mt-1 text-base font-black text-cyan-400" dir="ltr">
                    {forensics.ratios.cash_ratio != null ? forensics.ratios.cash_ratio.toFixed(2) : '—'}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">بدهی به حقوق مالکانه</div>
                  <div className="tnum mt-1 text-base font-black text-amber-400" dir="ltr">
                    {forensics.ratios.debt_to_equity != null ? forensics.ratios.debt_to_equity.toFixed(2) : '—'}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">حاشیه سود ناخالص</div>
                  <div className="tnum mt-1 text-base font-black">
                    {fmtDigits(forensics.ratios.gross_margin_pct, settings.persian_digits)}٪
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">حاشیه سود خالص</div>
                  <div className="tnum mt-1 text-base font-black">
                    {fmtDigits(forensics.ratios.net_margin_pct, settings.persian_digits)}٪
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">پوشش نقدی بدهی (OCF)</div>
                  <div className="tnum mt-1 text-base font-black text-indigo-400" dir="ltr">
                    {forensics.ratios.operating_cashflow_ratio != null
                      ? forensics.ratios.operating_cashflow_ratio.toFixed(2)
                      : '—'}
                  </div>
                </div>
              </div>

              {/* v4.2.0 Altman Z''-Score, Quick Ratio, Working Capital & Cash Conversion Cycle */}
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">نسبت آنی (Quick Ratio)</div>
                  <div className="tnum mt-1 text-sm font-black text-sky-400" dir="ltr">
                    {forensics.ratios.quick_ratio != null ? forensics.ratios.quick_ratio.toFixed(2) : '—'}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">سرمایه در گردش خالص</div>
                  <div className="tnum mt-1 text-sm font-black">
                    {fmtMoney(forensics.ratios.working_capital_irt ?? 0, 'IRT', settings)}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">چرخه تبدیل نقد (CCC / روز)</div>
                  <div className="tnum mt-1 text-xs font-bold text-indigo-300" dir="ltr">
                    {forensics.ratios.cash_conversion_cycle_days != null
                      ? `${forensics.ratios.cash_conversion_cycle_days}d (DSO ${forensics.ratios.dso_days ?? 0} | DIO ${forensics.ratios.dio_days ?? 0} | DPO ${forensics.ratios.dpo_days ?? 0})`
                      : '—'}
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">شاخص ریسک آلتمن (&apos;&apos;Altman Z)</div>
                  <div className="mt-1 flex items-center justify-between gap-2 text-xs font-black">
                    <span className="tnum text-emerald-400" dir="ltr">
                      {forensics.ratios.altman_z_double_prime != null
                        ? forensics.ratios.altman_z_double_prime.toFixed(2)
                        : '—'}
                    </span>
                    {forensics.ratios.altman_zone_fa && (
                      <span className="truncate text-[10px] font-bold text-[var(--text-secondary)]">
                        {forensics.ratios.altman_zone_fa}
                      </span>
                    )}
                  </div>
                </div>
              </div>

              <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
                {/* Benford's Law First-Digit Chart */}
                <div className="surface-inset p-4 space-y-3 lg:col-span-6">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="text-xs font-bold">آزمون قانون بنفورد (رقم اول مبالغ)</div>
                    <span className="tnum rounded-full bg-indigo-500/15 px-2.5 py-0.5 text-[10px] font-bold text-indigo-300" dir="ltr">
                      n={forensics.benford.sample_size} | MAD={forensics.benford.mad.toFixed(4)} | χ²={forensics.benford.chi_square.toFixed(1)}
                    </span>
                  </div>
                  <div className="text-[11px] text-[var(--text-secondary)]">{forensics.benford.conformity_fa}</div>
                  {forensics.benford_second_digit && (
                    <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-[10px]">
                      <span className="font-bold text-cyan-400">
                        آزمون رقم دوم بنفورد (۰ تا ۹): {forensics.benford_second_digit.conformity_fa}
                      </span>
                      <span className="tnum text-[var(--text-muted)]" dir="ltr">
                        MAD₂={forensics.benford_second_digit.mad.toFixed(4)}
                      </span>
                    </div>
                  )}
                  <div className="space-y-1.5 pt-1">
                    {forensics.benford.digits.map((d) => (
                      <div key={d.digit} className="grid grid-cols-12 items-center gap-2 text-[11px]">
                        <span className="tnum col-span-1 font-mono font-bold">{fmtDigits(d.digit, settings.persian_digits)}</span>
                        <div className="col-span-8 space-y-0.5">
                          <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                            <div
                              className="h-full rounded-full bg-indigo-500"
                              style={{ width: `${Math.min(100, d.observed_pct * 2.2)}%` }}
                              title={`مشاهده‌شده: ${d.observed_pct}%`}
                            />
                          </div>
                          <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
                            <div
                              className="h-full rounded-full bg-emerald-500/60"
                              style={{ width: `${Math.min(100, d.expected_pct * 2.2)}%` }}
                              title={`انتظار بنفورد: ${d.expected_pct}%`}
                            />
                          </div>
                        </div>
                        <span className="tnum col-span-3 text-left text-[10px] text-[var(--text-muted)]" dir="ltr">
                          {d.observed_pct.toFixed(1)}% / {d.expected_pct.toFixed(1)}%
                        </span>
                      </div>
                    ))}
                  </div>
                </div>

                {/* Forensic Findings */}
                <div className="surface-inset p-4 space-y-2.5 lg:col-span-6">
                  <div className="flex items-center justify-between">
                    <div className="text-xs font-bold">هشدارهای ممیزی، پرداخت تکراری و ناهنجاری‌ها</div>
                    <span className="tnum text-[11px] text-[var(--text-muted)]">
                      {fmtDigits(forensics.findings.length, settings.persian_digits)} مورد
                    </span>
                  </div>
                  {forensics.findings.length === 0 ? (
                    <div className="flex items-center gap-2 rounded-xl border border-emerald-500/25 bg-emerald-500/10 p-3.5 text-xs text-emerald-400">
                      <CheckCircle2 className="h-4 w-4 shrink-0" />
                      <span>هیچ پرداخت تکراری، خردکردن فاکتور یا ناهنجاری آماری در دفتر کل یافت نشد.</span>
                    </div>
                  ) : (
                    <div className="max-h-64 space-y-2 overflow-y-auto pr-1">
                      {forensics.findings.map((f, i) => (
                        <div
                          key={`${f.code}_${i}`}
                          className={`rounded-xl border p-3 text-xs ${
                            f.severity === 'high'
                              ? 'border-rose-500/35 bg-rose-500/10'
                              : f.severity === 'medium'
                              ? 'border-amber-500/35 bg-amber-500/10'
                              : 'border-sky-500/30 bg-sky-500/10'
                          }`}
                        >
                          <div className="flex items-center justify-between gap-2">
                            <span className="font-bold">{f.title_fa}</span>
                            <span
                              className={`shrink-0 rounded-full px-2 py-0.5 text-[10px] font-bold ${
                                f.severity === 'high'
                                  ? 'bg-rose-500/20 text-rose-400'
                                  : f.severity === 'medium'
                                  ? 'bg-amber-500/20 text-amber-400'
                                  : 'bg-sky-500/20 text-sky-400'
                              }`}
                            >
                              {f.severity === 'high' ? 'مهم' : f.severity === 'medium' ? 'بررسی' : 'اطلاع'}
                            </span>
                          </div>
                          <div className="mt-1 text-[11px] text-[var(--text-secondary)]">{f.detail_fa}</div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              </div>
            </div>
          )}
        </div>
      )}

      {/* Manual Balanced Journal Modal */}
      {journalModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setJournalModal(false)}>
          <div className="surface-card animate-in max-h-[88vh] w-full max-w-2xl overflow-y-auto p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">ثبت سند حسابداری دستی دوطرفه</h3>
              <button onClick={() => setJournalModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateManualJournal} className="space-y-3">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <input required value={jDesc} onChange={(e) => setJDesc(e.target.value)} placeholder="شرح کلی سند *" className="input-field sm:col-span-2" />
                <JalaliDatePicker value={jDate} onChange={setJDate} persianDigits={settings.persian_digits} placeholder="تاریخ سند" />
              </div>

              <div className="space-y-2">
                {jLines.map((ln, idx) => (
                  <div key={idx} className="grid grid-cols-12 gap-2">
                    <select
                      value={ln.gl_code}
                      onChange={(e) => setJLines(jLines.map((x, i) => (i === idx ? { ...x, gl_code: e.target.value } : x)))}
                      className="input-field col-span-4 !text-xs"
                    >
                      {glAccounts.map((g) => (
                        <option key={g.code} value={g.code}>{g.code} — {g.name}</option>
                      ))}
                    </select>
                    <input
                      value={ln.description}
                      onChange={(e) => setJLines(jLines.map((x, i) => (i === idx ? { ...x, description: e.target.value } : x)))}
                      placeholder="شرح ردیف"
                      className="input-field col-span-4 !text-xs"
                    />
                    <input
                      value={ln.debit}
                      onChange={(e) => setJLines(jLines.map((x, i) => (i === idx ? { ...x, debit: e.target.value, credit: e.target.value ? '' : x.credit } : x)))}
                      placeholder="بدهکار"
                      className="input-field tnum col-span-2 !text-xs"
                      dir="ltr"
                    />
                    <input
                      value={ln.credit}
                      onChange={(e) => setJLines(jLines.map((x, i) => (i === idx ? { ...x, credit: e.target.value, debit: e.target.value ? '' : x.debit } : x)))}
                      placeholder="بستانکار"
                      className="input-field tnum col-span-2 !text-xs"
                      dir="ltr"
                    />
                  </div>
                ))}
                <button
                  type="button"
                  onClick={() => setJLines([...jLines, { gl_code: '6100', description: '', debit: '', credit: '' }])}
                  className="text-xs font-bold text-indigo-400 hover:underline cursor-pointer"
                >
                  + افزودن ردیف سند
                </button>
              </div>

              <div
                className={`flex items-center justify-between rounded-xl px-4 py-2.5 text-xs font-bold ${
                  manualBalanced ? 'bg-emerald-500/15 text-emerald-400' : 'bg-rose-500/15 text-rose-400'
                }`}
              >
                <span className="tnum">جمع بدهکار: {fmtMoney(manualDebit, 'IRT', settings)}</span>
                <span className="tnum">جمع بستانکار: {fmtMoney(manualCredit, 'IRT', settings)}</span>
                <span>{manualBalanced ? '✓ تراز است' : 'اختلاف دارد'}</span>
              </div>

              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setJournalModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" disabled={!manualBalanced} className="btn-primary disabled:opacity-40">ثبت سند تراز</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
