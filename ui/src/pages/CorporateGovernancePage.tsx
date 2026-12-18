import React, { useEffect, useState } from 'react';
import {
  Activity,
  Award,
  CheckCircle2,
  Download,
  FileCheck2,
  FileSpreadsheet,
  Landmark,
  Lock,
  Plus,
  Printer,
  RefreshCw,
  ShieldCheck,
  Trash2,
  Users,
  X,
} from 'lucide-react';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { api, downloadFromApi } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type {
  AssetImpairmentResult,
  CashFlowStatement,
  FiscalClosing,
  FixedAsset,
  IranianStandardsReport,
  LeaseScheduleReport,
  QuarterlyTaxReport,
  RevenueContract,
  Shareholder,
} from '../lib/types';

type GovTab = 'standards' | 'contracts' | 'tax' | 'cashflow' | 'shareholders' | 'closing';

export const CorporateGovernancePage: React.FC = () => {
  const { accounts, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<GovTab>('standards');
  const [fromDate, setFromDate] = useState('');
  const [toDate, setToDate] = useState('');

  const [standardsRep, setStandardsRep] = useState<IranianStandardsReport | null>(null);
  const [stdFilter, setStdFilter] = useState<'all' | 'applicable' | 'action' | 'superseded' | 'specialized'>('all');
  const [contracts, setContracts] = useState<RevenueContract[]>([]);
  const [taxRep, setTaxRep] = useState<QuarterlyTaxReport | null>(null);
  const [cashFlow, setCashFlow] = useState<CashFlowStatement | null>(null);
  const [shareholders, setShareholders] = useState<Shareholder[]>([]);
  const [closings, setClosings] = useState<FiscalClosing[]>([]);
  const [busyAction, setBusyAction] = useState<string | null>(null);

  // v4.0 Standard 44 Full Amortization Schedule & Standard 32 Asset Impairment
  const [assets, setAssets] = useState<FixedAsset[]>([]);
  const [leaseTitle, setLeaseTitle] = useState('اجاره دفتر مرکزی');
  const [leaseRent, setLeaseRent] = useState('50000000');
  const [leaseMonths, setLeaseMonths] = useState('12');
  const [leaseRate, setLeaseRate] = useState('24');
  const [leaseSchedule, setLeaseSchedule] = useState<LeaseScheduleReport | null>(null);

  const [impAssetId, setImpAssetId] = useState('');
  const [impFairVal, setImpFairVal] = useState('');
  const [impValueInUse, setImpValueInUse] = useState('');
  const [impRes, setImpRes] = useState<AssetImpairmentResult | null>(null);

  // New Standard 43 Contract Modal
  const [contractModal, setContractModal] = useState(false);
  const [cCustomer, setCCustomer] = useState('');
  const [cTitle, setCTitle] = useState('');
  const [cNumber, setCNumber] = useState('');
  const [cAdvance, setCAdvance] = useState('');
  const [cAccId, setCAccId] = useState('');
  const [cObs, setCObs] = useState([
    { title: 'فاز ۱: تحلیل و تحویل اولیه', price: '', method: 'point_in_time' as 'point_in_time' | 'over_time' },
    { title: 'فاز ۲: تحویل نهایی و پشتیبانی', price: '', method: 'over_time' as 'point_in_time' | 'over_time' },
  ]);

  // New Shareholder Modal
  const [shModal, setShModal] = useState(false);
  const [shName, setShName] = useState('');
  const [shNid, setShNid] = useState('');
  const [shPct, setShPct] = useState('');
  const [shCap, setShCap] = useState('');
  const [shRole, setShRole] = useState('سهامدار');

  // Fiscal Year Closing form (with Art. 140 Legal Reserve)
  const [fyLabel, setFyLabel] = useState('سال مالی ۱۴۰۵');
  const [fyDate, setFyDate] = useState('');
  const [fyLock, setFyLock] = useState(true);
  const [fyLegalReserve, setFyLegalReserve] = useState(true);
  const [closingNow, setClosingNow] = useState(false);

  useEffect(() => {
    if (accounts.length > 0 && !cAccId) {
      setCAccId(accounts[0].id);
    }
  }, [accounts, cAccId]);

  useEffect(() => {
    Promise.all([
      api.getIranianStandardsCompliance(),
      api.listRevenueContracts(),
      api.getQuarterlyTaxReport(fromDate || undefined, toDate || undefined),
      api.getCashFlowStatement(fromDate || undefined, toDate || undefined),
      api.listShareholders(),
      api.listFiscalClosings(),
      api.listFixedAssets(),
    ])
      .then(([std, cnts, t, cf, sh, cl, fa]) => {
        setStandardsRep(std);
        setContracts(cnts);
        setTaxRep(t);
        setCashFlow(cf);
        setShareholders(sh);
        setClosings(cl);
        setAssets(fa);
        if (fa.length > 0 && !impAssetId) setImpAssetId(fa[0].id);
      })
      .catch(() => {});
  }, [refreshTrigger, fromDate, toDate]);

  const runPeriodEndAction = async (key: string, fn: () => Promise<string>) => {
    setBusyAction(key);
    try {
      const msg = await fn();
      pushToast('سند استاندارد حسابداری ایران ثبت شد', msg, 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در عملیات استاندارد', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setBusyAction(null);
    }
  };

  const handleCreateContract = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!cCustomer.trim() || !cTitle.trim()) return;
    const validObs = cObs
      .map((o) => ({
        title: o.title.trim(),
        allocated_price_irt: Number(toLatinDigits(o.price).replace(/,/g, '')) || 0,
        satisfaction_method: o.method,
      }))
      .filter((o) => o.title && o.allocated_price_irt > 0);
    if (validObs.length === 0) {
      pushToast('خطا', 'حداقل یک تعهد عملکردی با مبلغ معتبر وارد کنید', 'error');
      return;
    }
    try {
      await api.createRevenueContract({
        contract_number: cNumber.trim() || undefined,
        customer_name: cCustomer.trim(),
        title: cTitle.trim(),
        initial_advance_irt: Number(toLatinDigits(cAdvance).replace(/,/g, '')) || 0,
        account_id: cAccId || undefined,
        obligations: validObs,
      });
      setContractModal(false);
      setCCustomer('');
      setCTitle('');
      setCNumber('');
      setCAdvance('');
      pushToast('قرارداد استاندارد ۴۳ ثبت شد', 'پیش‌دریافت در سرفصل تعهد قراردادی ۲۱۶۰ نگهداری شد', 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت قرارداد ناموفق بود', 'error');
    }
  };

  const handleAddShareholder = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!shName.trim()) return;
    try {
      await api.createShareholder({
        full_name: shName.trim(),
        national_id: shNid.trim() || undefined,
        share_percent: Number(toLatinDigits(shPct)) || 0,
        contributed_capital_irt: Number(toLatinDigits(shCap).replace(/,/g, '')) || 0,
        role_title: shRole.trim() || 'سهامدار',
      });
      setShModal(false);
      setShName('');
      setShNid('');
      setShPct('');
      setShCap('');
      pushToast('سهامدار جدید ثبت شد', shName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ثبت سهامدار ناموفق بود', 'error');
    }
  };

  const handleCloseFiscalYear = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!fyLabel.trim()) return;
    if (
      !confirm(
        `آیا مطمئنید حساب‌های موقت «${fyLabel}» بسته شود${fyLegalReserve ? '، ۵٪ اندوخته قانونی ماده ۱۴۰ (۳۱۵۰) تخصیص یابد' : ''} و مانده سود/زیان به سود انباشته (۳۲۰۰) منتقل شود؟`
      )
    )
      return;
    setClosingNow(true);
    try {
      const res = await api.closeFiscalYear({
        fiscal_year_label: fyLabel.trim(),
        closing_date: fyDate || undefined,
        lock_period: fyLock,
        allocate_legal_reserve: fyLegalReserve,
      });
      pushToast(
        'سال مالی با موفقیت بسته شد',
        `سود خالص: ${fmtMoney(res.net_profit_irt, 'IRT', settings)} | اندوخته قانونی ماده ۱۴۰: ${fmtMoney(res.legal_reserve_irt ?? 0, 'IRT', settings)}`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در بستن سال مالی', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setClosingNow(false);
    }
  };

  const totalPct = shareholders.reduce((s, x) => s + x.share_percent, 0);
  const totalCap = shareholders.reduce((s, x) => s + x.contributed_capital_irt, 0);

  const filteredStandards = (standardsRep?.standards ?? []).filter((s) => {
    if (stdFilter === 'applicable') return s.applies_to_edition;
    if (stdFilter === 'action') return s.status === 'action_recommended';
    if (stdFilter === 'superseded') return s.status === 'superseded';
    if (stdFilter === 'specialized') return s.status === 'specialized_manual_gl';
    return true;
  });

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Top Tabs */}
      <div className="no-print surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex flex-wrap gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          {[
            { id: 'standards' as const, label: '۴۴ استاندارد حسابداری ایران', icon: Award },
            { id: 'contracts' as const, label: 'قراردادها (استاندارد ۴۳)', icon: FileCheck2 },
            { id: 'tax' as const, label: 'معاملات فصلی (ماده ۱۶۹)', icon: FileSpreadsheet },
            { id: 'cashflow' as const, label: 'جریان نقدی (استاندارد ۲)', icon: Activity },
            { id: 'shareholders' as const, label: 'سهامداران و سرمایه', icon: Users },
            { id: 'closing' as const, label: 'بستن سال (ماده ۱۴۰ / ۳۲۰۰)', icon: Lock },
          ].map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`flex items-center gap-1.5 rounded-lg px-3 py-2 text-xs font-bold cursor-pointer ${
                  tab === t.id ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                {t.label}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          {tab === 'tax' && (
            <button
              onClick={async () => {
                try {
                  const qs = new URLSearchParams();
                  if (fromDate) qs.set('from_date', fromDate);
                  if (toDate) qs.set('to_date', toDate);
                  const q = qs.toString();
                  await downloadFromApi(
                    `/api/v1/corporate/export/vat-csv${q ? `?${q}` : ''}`,
                    'nero-corporate-quarterly-vat.csv'
                  );
                  pushToast('فایل اکسل معاملات فصلی دانلود شد', '', 'success');
                } catch (err) {
                  pushToast('خطا در دانلود', err instanceof Error ? err.message : 'ناموفق', 'error');
                }
              }}
              className="btn-ghost !py-2 !text-xs text-emerald-400"
            >
              <Download className="h-3.5 w-3.5" />
              خروجی اکسل فصلی (CSV)
            </button>
          )}
          <button onClick={() => window.print()} className="btn-ghost !py-2 !text-xs">
            <Printer className="h-3.5 w-3.5" />
            چاپ رسمی
          </button>
        </div>
      </div>

      {/* TAB 0: IRANIAN NATIONAL ACCOUNTING STANDARDS 1-43 COMPLIANCE & PERIOD-END OPERATIONS */}
      {tab === 'standards' && standardsRep && (
        <div className="space-y-5">
          {/* Executive Standards KPI Banner */}
          <div className="surface-card p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-4">
              <div className="flex items-center gap-3">
                <div className="flex h-12 w-12 items-center justify-center rounded-2xl bg-cyan-500/15 text-cyan-400">
                  <ShieldCheck className="h-6 w-6" />
                </div>
                <div>
                  <h2 className="text-base font-black">
                    انطباق با مجموعه رسمی ۴۴ استاندارد حسابداری ایران (سازمان حسابرسی — audit.org.ir)
                  </h2>
                  <p className="mt-0.5 text-xs text-[var(--text-muted)]">{standardsRep.effective_note_fa}</p>
                </div>
              </div>
              <div className="flex items-center gap-3">
                <div className="rounded-2xl border border-cyan-500/30 bg-cyan-500/10 px-4 py-2 text-center">
                  <div className="text-[10px] text-[var(--text-muted)]">درصد انطباق عملیاتی</div>
                  <div className="tnum text-xl font-black text-cyan-400">
                    {fmtDigits(standardsRep.compliance_percent, settings.persian_digits)}٪
                  </div>
                </div>
              </div>
            </div>

            {/* 4 One-Click Period-End Iranian Standard Actions */}
            <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-4">
              {/* Std 16: FX Revaluation */}
              <div className="surface-inset flex flex-col justify-between p-4 space-y-3">
                <div>
                  <div className="flex items-center justify-between text-xs font-black text-cyan-400">
                    <span>استاندارد ۱۶ — تسعیر ارز</span>
                    <span className="font-mono text-[10px]">۴۳۱۰ / ۶۴۲۰</span>
                  </div>
                  <div className="mt-1.5 text-[11px] text-[var(--text-secondary)]">
                    تفاوت تسعیر {fmtDigits(standardsRep.quick_actions.fx_accounts_count, settings.persian_digits)} حساب ارزی/طلا:
                  </div>
                  <div className="tnum mt-1 text-sm font-black">
                    {fmtMoney(standardsRep.quick_actions.estimated_fx_revaluation_diff_irt, 'IRT', settings, true)}
                  </div>
                </div>
                <button
                  disabled={busyAction === 'fx'}
                  onClick={() =>
                    runPeriodEndAction('fx', async () => {
                      const r = await api.runFxRevaluation();
                      return r.journal_entry_id
                        ? `تسعیر ${r.accounts_revalued} حساب (خالص: ${fmtMoney(r.net_effect_irt, 'IRT', settings, true)}) ثبت شد`
                        : 'حساب‌های ارزی با نرخ روز کاملاً همگام هستند';
                    })
                  }
                  className="btn-ghost w-full justify-center !py-1.5 !text-xs border-cyan-500/30 text-cyan-400"
                >
                  <RefreshCw className={`h-3.5 w-3.5 ${busyAction === 'fx' ? 'animate-spin' : ''}`} />
                  اجرای سند تسعیر ارز
                </button>
              </div>

              {/* Std 33: Severance Reserve */}
              <div className="surface-inset flex flex-col justify-between p-4 space-y-3">
                <div>
                  <div className="flex items-center justify-between text-xs font-black text-indigo-400">
                    <span>استاندارد ۳۳ — ذخیره سنوات</span>
                    <span className="font-mono text-[10px]">۶۳۲۰ / ۲۳۱۰</span>
                  </div>
                  <div className="mt-1.5 text-[11px] text-[var(--text-secondary)]">
                    کسری ذخیره مزایای پایان خدمت پرسنل:
                  </div>
                  <div className="tnum mt-1 text-sm font-black text-amber-400">
                    {fmtMoney(standardsRep.quick_actions.estimated_severance_gap_irt, 'IRT', settings)}
                  </div>
                </div>
                <button
                  disabled={busyAction === 'sev'}
                  onClick={() =>
                    runPeriodEndAction('sev', async () => {
                      const r = await api.postSeveranceAccrual();
                      return r.journal_entry_id
                        ? `ذخیره سنوات برای ${r.employees_count} پرسنل به مبلغ ${fmtMoney(r.adjustment_posted_irt, 'IRT', settings)} ثبت شد`
                        : 'ذخیره سنوات خدمت پرسنل به‌روز است';
                    })
                  }
                  className="btn-ghost w-full justify-center !py-1.5 !text-xs border-indigo-500/30 text-indigo-400"
                >
                  ثبت سند ذخیره سنوات
                </button>
              </div>

              {/* Std 35: Corporate Income Tax 25% */}
              <div className="surface-inset flex flex-col justify-between p-4 space-y-3">
                <div>
                  <div className="flex items-center justify-between text-xs font-black text-amber-400">
                    <span>استاندارد ۳۵ — مالیات ۲۵٪</span>
                    <span className="font-mono text-[10px]">۶۵۰۰ / ۲۲۱۰</span>
                  </div>
                  <div className="mt-1.5 text-[11px] text-[var(--text-secondary)]">
                    ذخیره مالیات ماده ۱۰۵ روی سود قبل از مالیات:
                  </div>
                  <div className="tnum mt-1 text-sm font-black">
                    {fmtMoney(standardsRep.quick_actions.estimated_tax_provision_25pct_irt, 'IRT', settings)}
                  </div>
                </div>
                <button
                  disabled={busyAction === 'tax'}
                  onClick={() =>
                    runPeriodEndAction('tax', async () => {
                      const r = await api.postTaxProvision({ tax_rate_percent: 25 });
                      return r.journal_entry_id
                        ? `ذخیره مالیات ۲۵٪ به مبلغ ${fmtMoney(r.adjustment_posted_irt, 'IRT', settings)} ثبت شد`
                        : 'ذخیره مالیات بر درآمد دوره کامل و به‌روز است';
                    })
                  }
                  className="btn-ghost w-full justify-center !py-1.5 !text-xs border-amber-500/30 text-amber-400"
                >
                  ثبت ذخیره مالیات عملکرد
                </button>
              </div>

              {/* Art. 140 Legal Reserve + Std 43 Contract Liability */}
              <div className="surface-inset flex flex-col justify-between p-4 space-y-3">
                <div>
                  <div className="flex items-center justify-between text-xs font-black text-emerald-400">
                    <span>ماده ۱۴۰ و استاندارد ۴۳</span>
                    <span className="font-mono text-[10px]">۳۱۵۰ / ۲۱۶۰</span>
                  </div>
                  <div className="mt-1.5 space-y-1 text-[11px] text-[var(--text-secondary)]">
                    <div className="flex justify-between">
                      <span>اندوخته قانونی فعلی:</span>
                      <b className="tnum">{fmtMoney(standardsRep.quick_actions.current_legal_reserve_irt, 'IRT', settings)}</b>
                    </div>
                    <div className="flex justify-between">
                      <span>سقف ۱۰٪ سرمایه:</span>
                      <b className="tnum">{fmtMoney(standardsRep.quick_actions.legal_reserve_cap_irt, 'IRT', settings)}</b>
                    </div>
                    <div className="flex justify-between">
                      <span>تعهد قراردادی (۲۱۶۰):</span>
                      <b className="tnum text-cyan-400">
                        {fmtMoney(standardsRep.quick_actions.pending_contract_liability_irt, 'IRT', settings)}
                      </b>
                    </div>
                  </div>
                </div>
                <button
                  onClick={() => setTab('contracts')}
                  className="btn-ghost w-full justify-center !py-1.5 !text-xs border-emerald-500/30 text-emerald-400"
                >
                  مدیریت قراردادهای استاندارد ۴۳
                </button>
              </div>
            </div>

            {/* v4.0 Standard 44 Full Amortization Schedule & Standard 32 Asset Impairment */}
            <div className="grid grid-cols-1 gap-4 pt-2 xl:grid-cols-2">
              {/* Standard 44 Lease Schedule */}
              <div className="surface-inset p-4 space-y-3">
                <div className="flex items-center justify-between text-xs font-black">
                  <span>جدول کامل استهلاک اجاره — استاندارد ۴۴ (IFRS 16)</span>
                  <span className="font-mono text-[10px] text-[var(--text-muted)]">۱۵۵۰ / ۲۳۲۰</span>
                </div>
                <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
                  <input value={leaseTitle} onChange={(e) => setLeaseTitle(e.target.value)} placeholder="عنوان قرارداد" className="input-field !py-1.5 !text-xs col-span-2" />
                  <input value={leaseRent} onChange={(e) => setLeaseRent(e.target.value)} placeholder="اجاره ماهانه" className="input-field !py-1.5 !text-xs tnum" dir="ltr" />
                  <input value={leaseMonths} onChange={(e) => setLeaseMonths(e.target.value)} placeholder="تعداد ماه" className="input-field !py-1.5 !text-xs tnum" dir="ltr" />
                </div>
                <div className="flex flex-wrap items-center gap-2">
                  <input value={leaseRate} onChange={(e) => setLeaseRate(e.target.value)} placeholder="نرخ تنزیل سالانه %" className="input-field !w-40 !py-1.5 !text-xs tnum" dir="ltr" />
                  <button
                    type="button"
                    onClick={async () => {
                      try {
                        const sched = await api.calculateStd44LeaseSchedule({
                          asset_title: leaseTitle.trim() || 'قرارداد اجاره',
                          monthly_payment_irt: Number(toLatinDigits(leaseRent).replace(/,/g, '')) || 0,
                          term_months: Math.max(1, Number(toLatinDigits(leaseMonths)) || 12),
                          annual_discount_rate_pct: Number(toLatinDigits(leaseRate)) || 24,
                        });
                        setLeaseSchedule(sched);
                      } catch (err) {
                        pushToast('خطا', err instanceof Error ? err.message : 'محاسبه ناموفق بود', 'error');
                      }
                    }}
                    className="btn-primary !py-1.5 !text-xs"
                  >
                    محاسبه جدول اقساط و ROU
                  </button>
                </div>
                {leaseSchedule && (
                  <div className="space-y-2">
                    <div className="flex flex-wrap justify-between gap-2 rounded-lg bg-[var(--bg-surface)] p-2.5 text-[11px]">
                      <span>ارزش فعلی اولیه (۱۵۵۰ / ۲۳۲۰): <b className="tnum">{fmtMoney(leaseSchedule.initial_rou_and_liability_irt, 'IRT', settings)}</b></span>
                      <span>جمع بهره کل: <b className="tnum text-amber-500">{fmtMoney(leaseSchedule.total_interest_irt, 'IRT', settings)}</b></span>
                    </div>
                    <div className="max-h-44 overflow-y-auto rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)]">
                      <table className="ledger-table">
                        <thead>
                          <tr>
                            <th>ماه</th>
                            <th>بهره</th>
                            <th>اصل بدهی</th>
                            <th>مانده بدهی</th>
                            <th>مانده ROU</th>
                          </tr>
                        </thead>
                        <tbody>
                          {leaseSchedule.rows.map((r) => (
                            <tr key={r.month}>
                              <td className="tnum">{fmtDigits(r.month, settings.persian_digits)}</td>
                              <td className="tnum">{fmtMoney(r.interest_irt, 'IRT', settings)}</td>
                              <td className="tnum">{fmtMoney(r.principal_irt, 'IRT', settings)}</td>
                              <td className="tnum font-bold">{fmtMoney(r.closing_liability_irt, 'IRT', settings)}</td>
                              <td className="tnum">{fmtMoney(r.closing_rou_nbv_irt, 'IRT', settings)}</td>
                            </tr>
                          ))}
                        </tbody>
                      </table>
                    </div>
                  </div>
                )}
              </div>

              {/* Standard 32 Asset Impairment Test */}
              <div className="surface-inset p-4 space-y-3">
                <div className="flex items-center justify-between text-xs font-black">
                  <span>آزمون کاهش ارزش دارایی ثابت — استاندارد ۳۲</span>
                  <span className="font-mono text-[10px] text-[var(--text-muted)]">۶۴۵۰ / ۱۵۹۰</span>
                </div>
                <select value={impAssetId} onChange={(e) => setImpAssetId(e.target.value)} className="input-field !py-1.5 !text-xs">
                  {assets.map((a) => (
                    <option key={a.id} value={a.id}>
                      {a.name} (ارزش دفتری: {fmtMoney(a.book_value_irt, 'IRT', settings)})
                    </option>
                  ))}
                </select>
                <div className="grid grid-cols-2 gap-2">
                  <input value={impFairVal} onChange={(e) => setImpFairVal(e.target.value)} placeholder="خالص ارزش فروش (تومان)" className="input-field !py-1.5 !text-xs tnum" dir="ltr" />
                  <input value={impValueInUse} onChange={(e) => setImpValueInUse(e.target.value)} placeholder="ارزش اقتصادی استفاده (تومان)" className="input-field !py-1.5 !text-xs tnum" dir="ltr" />
                </div>
                <div className="flex flex-wrap gap-2">
                  <button
                    type="button"
                    disabled={!impAssetId}
                    onClick={async () => {
                      const res = await api.testAssetImpairmentStd32({
                        asset_id: impAssetId,
                        fair_value_less_disposal_irt: Number(toLatinDigits(impFairVal).replace(/,/g, '')) || 0,
                        value_in_use_irt: Number(toLatinDigits(impValueInUse).replace(/,/g, '')) || 0,
                        post_voucher: false,
                      });
                      setImpRes(res);
                    }}
                    className="btn-ghost !py-1.5 !text-xs"
                  >
                    بررسی کاهش ارزش
                  </button>
                  <button
                    type="button"
                    disabled={!impAssetId}
                    onClick={async () => {
                      const res = await api.testAssetImpairmentStd32({
                        asset_id: impAssetId,
                        fair_value_less_disposal_irt: Number(toLatinDigits(impFairVal).replace(/,/g, '')) || 0,
                        value_in_use_irt: Number(toLatinDigits(impValueInUse).replace(/,/g, '')) || 0,
                        post_voucher: true,
                      });
                      setImpRes(res);
                      if (res.journal_entry_id) {
                        pushToast('سند استاندارد ۳۲ ثبت شد', `زیان کاهش ارزش: ${fmtMoney(res.impairment_loss_irt, 'IRT', settings)}`, 'success');
                        await refreshAll();
                      }
                    }}
                    className="btn-primary !py-1.5 !text-xs"
                  >
                    ثبت سند کاهش ارزش
                  </button>
                </div>
                {impRes && (
                  <div className="rounded-lg bg-[var(--bg-surface)] p-3 text-xs space-y-1 border border-[var(--border-subtle)]">
                    <div className="flex justify-between">
                      <span>ارزش بازیافتنی (بیشینه فروش/استفاده):</span>
                      <b className="tnum">{fmtMoney(impRes.recoverable_amount_irt, 'IRT', settings)}</b>
                    </div>
                    <div className="flex justify-between">
                      <span>نتیجه آزمون:</span>
                      <b className={`tnum ${impRes.impaired ? 'text-rose-500' : 'text-emerald-500'}`}>
                        {impRes.impaired ? `کاهش ارزش: ${fmtMoney(impRes.impairment_loss_irt, 'IRT', settings)}` : '✓ بدون کاهش ارزش'}
                      </b>
                    </div>
                  </div>
                )}
              </div>
            </div>
          </div>

          {/* Complete 43 Iranian Standards Table */}
          <div className="surface-card overflow-hidden">
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] px-5 py-3.5">
              <div className="text-sm font-black">
                جدول جامع ۴۴ استاندارد حسابداری ایران (سازمان حسابرسی — شماره ۱ تا ۴۴)
              </div>
              <div className="flex flex-wrap gap-1 rounded-xl bg-[var(--bg-surface-2)] p-1 text-[11px]">
                {[
                  { id: 'all' as const, label: `همه (${fmtDigits(standardsRep.standards.length, settings.persian_digits)})` },
                  { id: 'applicable' as const, label: `عملیاتی شرکت (${fmtDigits(standardsRep.applicable_count, settings.persian_digits)})` },
                  { id: 'action' as const, label: `نیاز به اقدام (${fmtDigits(standardsRep.action_recommended_count, settings.persian_digits)})` },
                  { id: 'superseded' as const, label: `جایگزین/ادغام (${fmtDigits(standardsRep.superseded_count, settings.persian_digits)})` },
                  { id: 'specialized' as const, label: `صنعت خاص (${fmtDigits(standardsRep.specialized_count, settings.persian_digits)})` },
                ].map((f) => (
                  <button
                    key={f.id}
                    onClick={() => setStdFilter(f.id)}
                    className={`rounded-lg px-2.5 py-1 font-bold cursor-pointer ${
                      stdFilter === f.id ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
                    }`}
                  >
                    {f.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="overflow-x-auto">
              <table className="w-full text-right text-xs">
                <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                  <tr>
                    <th className="px-4 py-2.5 w-16">شماره</th>
                    <th className="px-4 py-2.5">عنوان رسمی استاندارد</th>
                    <th className="px-4 py-2.5">وضعیت انطباق</th>
                    <th className="px-4 py-2.5">کدینگ کل</th>
                    <th className="px-4 py-2.5">توضیحات ممیزی زنده</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {filteredStandards.map((s) => (
                    <tr key={s.number} className="hover:bg-[var(--bg-surface-2)]/40">
                      <td className="tnum px-4 py-2.5 font-black text-cyan-400">
                        #{fmtDigits(s.number, settings.persian_digits)}
                      </td>
                      <td className="px-4 py-2.5">
                        <div className="font-bold">{s.title_fa}</div>
                        <div className="text-[10px] text-[var(--text-muted)]">{s.revision_fa}</div>
                      </td>
                      <td className="px-4 py-2.5">
                        <span
                          className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
                            s.status === 'compliant'
                              ? 'bg-emerald-500/15 text-emerald-400'
                              : s.status === 'action_recommended'
                              ? 'bg-amber-500/15 text-amber-400'
                              : s.status === 'superseded'
                              ? 'bg-indigo-500/15 text-indigo-300'
                              : 'bg-slate-500/15 text-[var(--text-muted)]'
                          }`}
                        >
                          {s.status === 'compliant'
                            ? '✓ منطبق و فعال'
                            : s.status === 'action_recommended'
                            ? '⚡ توصیه پایان دوره'
                            : s.status === 'superseded'
                            ? '↪ جایگزین / ادغام‌شده'
                            : 'صنعت خاص / سند دستی'}
                        </span>
                      </td>
                      <td className="px-4 py-2.5 font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">
                        {s.gl_codes.length > 0 ? s.gl_codes.join(', ') : '—'}
                      </td>
                      <td className="px-4 py-2.5 text-[11px] text-[var(--text-secondary)]">{s.detail_fa}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        </div>
      )}

      {/* TAB 1: STANDARD 43 (IFRS 15 — EFFECTIVE 1404) REVENUE CONTRACTS */}
      {tab === 'contracts' && (
        <div className="space-y-4">
          <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-5">
            <div>
              <h3 className="text-sm font-black">
                مدیریت قراردادهای مشتریان و تعهدات عملکردی — استاندارد حسابداری شماره ۴۳ (معادل IFRS 15)
              </h3>
              <p className="mt-0.5 text-xs text-[var(--text-muted)]">
                لازم‌الاجرا از ۱۴۰۴ (جایگزین استانداردهای ۳، ۹ و ۲۹): پیش‌دریافت‌ها ابتدا در بدهی قراردادی (۲۱۶۰) ثبت و صرفاً پس از تحقق تعهد عملکردی به درآمد (۴۱۰۰) تبدیل می‌شوند.
              </p>
            </div>
            <button onClick={() => setContractModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              ثبت قرارداد جدید (استاندارد ۴۳)
            </button>
          </div>

          <div className="space-y-4">
            {contracts.map((c) => {
              const pct = c.total_price_irt > 0 ? Math.min(100, Math.round((c.recognized_revenue_irt / c.total_price_irt) * 100)) : 0;
              return (
                <div key={c.id} className="surface-card p-5 space-y-4">
                  <div className="flex flex-wrap items-start justify-between gap-3 border-b border-[var(--border-subtle)] pb-3">
                    <div>
                      <div className="flex items-center gap-2">
                        <span className="rounded-md bg-cyan-500/15 px-2 py-0.5 font-mono text-[11px] font-bold text-cyan-400" dir="ltr">
                          {c.contract_number}
                        </span>
                        <h4 className="text-sm font-black">{c.title}</h4>
                        <span
                          className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                            c.status === 'completed'
                              ? 'bg-emerald-500/15 text-emerald-400'
                              : 'bg-indigo-500/15 text-indigo-400'
                          }`}
                        >
                          {c.status === 'completed' ? 'تکمیل‌شده' : 'قرارداد فعال'}
                        </span>
                      </div>
                      <div className="mt-1 text-xs text-[var(--text-muted)]">
                        مشتری: <b className="text-[var(--text-primary)]">{c.customer_name}</b> • شروع:{' '}
                        <span className="tnum">{fmtDigits(c.jalali_start_date, settings.persian_digits)}</span>
                      </div>
                    </div>
                    <div className="grid grid-cols-3 gap-3 text-xs tnum">
                      <div className="surface-inset px-3 py-2">
                        <div className="text-[10px] text-[var(--text-muted)]">مبلغ کل قرارداد</div>
                        <div className="font-black">{fmtMoney(c.total_price_irt, 'IRT', settings)}</div>
                      </div>
                      <div className="surface-inset px-3 py-2">
                        <div className="text-[10px] text-[var(--text-muted)]">پیش‌دریافت (۲۱۶۰)</div>
                        <div className="font-black text-amber-400">{fmtMoney(c.deferred_liability_irt, 'IRT', settings)}</div>
                      </div>
                      <div className="surface-inset px-3 py-2">
                        <div className="text-[10px] text-[var(--text-muted)]">درآمد شناسایی‌شده ({fmtDigits(pct, settings.persian_digits)}٪)</div>
                        <div className="font-black text-emerald-400">{fmtMoney(c.recognized_revenue_irt, 'IRT', settings)}</div>
                      </div>
                    </div>
                  </div>

                  {/* Performance Obligations List */}
                  <div className="space-y-2">
                    <div className="text-[11px] font-bold text-[var(--text-muted)]">
                      تعهدات عملکردی تفکیک‌شده (مراحل ۲ تا ۵ استاندارد ۴۳):
                    </div>
                    {c.obligations.map((ob) => (
                      <div
                        key={ob.id}
                        className="surface-inset flex flex-wrap items-center justify-between gap-3 p-3 text-xs"
                      >
                        <div>
                          <div className="font-bold">{ob.title}</div>
                          <div className="mt-0.5 text-[11px] text-[var(--text-muted)] tnum">
                            مبلغ تخصیص‌یافته: <b>{fmtMoney(ob.allocated_price_irt, 'IRT', settings)}</b> • روش:{' '}
                            {ob.satisfaction_method === 'over_time' ? 'در طول زمان (Over Time)' : 'در یک مقطع زمانی (Point in Time)'} • شناسایی‌شده:{' '}
                            <b className="text-emerald-400">{fmtMoney(ob.recognized_irt, 'IRT', settings)}</b>
                          </div>
                        </div>
                        {ob.status === 'satisfied' ? (
                          <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-3 py-1 text-[11px] font-bold text-emerald-400">
                            <CheckCircle2 className="h-3.5 w-3.5" />
                            تحقق‌یافته و شناسایی در ۴۱۰۰
                          </span>
                        ) : (
                          <button
                            disabled={busyAction === ob.id}
                            onClick={() =>
                              runPeriodEndAction(ob.id, async () => {
                                await api.satisfyContractObligation(ob.id, { progress_percent: 100 });
                                return `درآمد تعهد «${ob.title}» در سرفصل ۴۱۰۰ شناسایی شد`;
                              })
                            }
                            className="btn-primary !py-1.5 !text-[11px]"
                          >
                            تحقق ۱۰۰٪ و شناسایی درآمد (۴۱۰۰)
                          </button>
                        )}
                      </div>
                    ))}
                  </div>
                </div>
              );
            })}
            {contracts.length === 0 && (
              <div className="surface-card py-12 text-center text-xs text-[var(--text-muted)]">
                هنوز قراردادی ثبت نشده است.
              </div>
            )}
          </div>
        </div>
      )}

      {/* Date Filter for Tax & Cash Flow */}
      {(tab === 'tax' || tab === 'cashflow') && (
        <div className="no-print surface-card flex flex-wrap items-end gap-3 p-4">
          <div className="w-48">
            <label className="mb-1 block text-[11px] text-[var(--text-muted)]">از تاریخ شمسی (اختیاری)</label>
            <JalaliDatePicker value={fromDate} onChange={setFromDate} persianDigits={settings.persian_digits} placeholder="ابتدای فصل / ماه" />
          </div>
          <div className="w-48">
            <label className="mb-1 block text-[11px] text-[var(--text-muted)]">تا تاریخ شمسی (اختیاری)</label>
            <JalaliDatePicker value={toDate} onChange={setToDate} persianDigits={settings.persian_digits} placeholder="پایان فصل / ماه" />
          </div>
          {(fromDate || toDate) && (
            <button onClick={() => { setFromDate(''); setToDate(''); }} className="btn-ghost !py-2 !text-xs">
              بازگشت به دوره جاری
            </button>
          )}
        </div>
      )}

      {/* TAB 2: QUARTERLY TAX & VAT REPORT */}
      {tab === 'tax' && taxRep && (
        <div className="space-y-5">
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">ارزش افزوده فروش (وصولی)</div>
              <div className="tnum mt-1 text-lg font-black text-emerald-400">{fmtMoney(taxRep.total_sales_vat_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">اعتبار ارزش افزوده خرید</div>
              <div className="tnum mt-1 text-lg font-black text-cyan-400">{fmtMoney(taxRep.total_purchases_vat_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">خالص مالیات ارزش افزوده قابل پرداخت</div>
              <div className="tnum mt-1 text-lg font-black text-amber-400">{fmtMoney(taxRep.net_vat_payable_irt, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">مالیات حقوق + کل بیمه دوره</div>
              <div className="tnum mt-1 text-lg font-black text-rose-400">
                {fmtMoney(taxRep.payroll_tax_withheld_irt + taxRep.social_security_total_irt, 'IRT', settings)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-5 lg:grid-cols-2">
            {[
              { title: `معاملات فروش فصلی (${fmtDigits(taxRep.from_jalali, settings.persian_digits)} تا ${fmtDigits(taxRep.to_jalali, settings.persian_digits)})`, rows: taxRep.sales_by_party },
              { title: 'معاملات خرید و تأمین فصلی (اعتبار مالیاتی)', rows: taxRep.purchases_by_party },
            ].map((sec) => (
              <div key={sec.title} className="surface-card overflow-hidden">
                <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">{sec.title}</div>
                <div className="overflow-x-auto">
                  <table className="w-full text-right text-xs">
                    <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                      <tr>
                        <th className="px-4 py-2.5">طرف حساب</th>
                        <th className="px-4 py-2.5">کد اقتصادی / ملی</th>
                        <th className="px-4 py-2.5">مشمول</th>
                        <th className="px-4 py-2.5">ارزش افزوده</th>
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-[var(--border-subtle)]">
                      {sec.rows.map((r, i) => (
                        <tr key={i}>
                          <td className="px-4 py-2.5 font-bold">{r.party_name}</td>
                          <td className="px-4 py-2.5 font-mono text-[11px] text-[var(--text-muted)]" dir="ltr">
                            {r.economic_code || r.national_id || '—'}
                          </td>
                          <td className="tnum px-4 py-2.5">{fmtMoney(r.taxable_amount_irt, 'IRT', settings)}</td>
                          <td className="tnum px-4 py-2.5 font-bold text-amber-400">{fmtMoney(r.vat_amount_irt, 'IRT', settings)}</td>
                        </tr>
                      ))}
                      {sec.rows.length === 0 && (
                        <tr><td colSpan={4} className="py-8 text-center text-[var(--text-muted)]">موردی در این بازه ثبت نشده است.</td></tr>
                      )}
                    </tbody>
                  </table>
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TAB 3: CASH FLOW STATEMENT (STANDARD 2 REVISED 1397) */}
      {tab === 'cashflow' && cashFlow && (
        <div className="surface-card p-6 space-y-5">
          <div className="flex flex-wrap items-center justify-between border-b border-[var(--border-subtle)] pb-3">
            <div>
              <h3 className="text-base font-black">صورت جریان‌های نقدی (استاندارد حسابداری شماره ۲ — تجدیدنظرشده ۱۳۹۷)</h3>
              <p className="text-xs text-[var(--text-muted)]">
                بازه: {fmtDigits(cashFlow.from_jalali, settings.persian_digits)} تا {fmtDigits(cashFlow.to_jalali, settings.persian_digits)}
              </p>
            </div>
            <div className="text-left">
              <div className="text-[11px] text-[var(--text-muted)]">مانده نقد و بانک پایان دوره</div>
              <div className="tnum text-lg font-black text-cyan-400">
                {fmtMoney(cashFlow.ending_cash_and_banks_irt, 'IRT', settings)}
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-3">
            {[
              { title: '۱. فعالیت‌های عملیاتی (Operating)', inn: cashFlow.operating_inflow_irt, out: cashFlow.operating_outflow_irt, net: cashFlow.net_operating_irt },
              { title: '۲. فعالیت‌های سرمایه‌گذاری (Investing)', inn: cashFlow.investing_inflow_irt, out: cashFlow.investing_outflow_irt, net: cashFlow.net_investing_irt },
              { title: '۳. فعالیت‌های تأمین مالی (Financing)', inn: cashFlow.financing_inflow_irt, out: cashFlow.financing_outflow_irt, net: cashFlow.net_financing_irt },
            ].map((sec) => (
              <div key={sec.title} className="surface-inset p-4 space-y-2.5 text-xs">
                <div className="font-black text-cyan-400">{sec.title}</div>
                <div className="flex justify-between"><span>ورودی نقد:</span><b className="tnum text-emerald-400">+{fmtMoney(sec.inn, 'IRT', settings)}</b></div>
                <div className="flex justify-between"><span>خروجی نقد:</span><b className="tnum text-rose-400">-{fmtMoney(sec.out, 'IRT', settings)}</b></div>
                <div className="flex justify-between border-t border-[var(--border-subtle)] pt-2 font-black">
                  <span>خالص بخش:</span>
                  <span className={`tnum ${sec.net >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
                    {fmtMoney(sec.net, 'IRT', settings, true)}
                  </span>
                </div>
              </div>
            ))}
          </div>

          <div className="flex items-center justify-between rounded-2xl border border-cyan-500/30 bg-cyan-500/10 p-4 text-sm font-black">
            <span>خالص تغییر در وجه نقد دوره:</span>
            <span className={`tnum text-base ${cashFlow.net_cash_change_irt >= 0 ? 'text-emerald-400' : 'text-rose-400'}`}>
              {fmtMoney(cashFlow.net_cash_change_irt, 'IRT', settings, true)}
            </span>
          </div>
        </div>
      )}

      {/* TAB 4: SHAREHOLDERS & CAP TABLE */}
      {tab === 'shareholders' && (
        <div className="space-y-4">
          <div className="surface-card flex flex-wrap items-center justify-between gap-3 p-5">
            <div>
              <h3 className="text-sm font-black">دفتر سهام و شرکاء ({fmtDigits(totalPct, settings.persian_digits)}٪ کل سهام)</h3>
              <p className="tnum text-xs text-[var(--text-muted)]">
                مجموع سرمایه ثبت‌شده و آورده سهامداران: <b className="text-emerald-400">{fmtMoney(totalCap, 'IRT', settings)}</b>
              </p>
            </div>
            <button onClick={() => setShModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              افزودن سهامدار جدید
            </button>
          </div>

          <div className="grid grid-cols-1 gap-4 md:grid-cols-2 lg:grid-cols-3">
            {shareholders.map((s) => (
              <div key={s.id} className="surface-card p-5 space-y-3">
                <div className="flex items-start justify-between">
                  <div>
                    <div className="text-sm font-black">{s.full_name}</div>
                    <div className="text-[11px] text-[var(--text-muted)]">{s.role_title}</div>
                  </div>
                  <button
                    onClick={async () => {
                      if (!confirm(`سهامدار «${s.full_name}» حذف شود؟`)) return;
                      try {
                        await api.deleteShareholder(s.id);
                        pushToast('سهامدار حذف شد', s.full_name, 'info');
                        await refreshAll();
                      } catch (err) {
                        pushToast('خطا', err instanceof Error ? err.message : 'حذف ناموفق بود', 'error');
                      }
                    }}
                    className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
                <div className="flex items-center justify-between text-xs">
                  <span className="rounded-full bg-indigo-500/15 px-2.5 py-0.5 font-bold text-indigo-400 tnum">
                    {fmtDigits(s.share_percent, settings.persian_digits)}٪ سهام
                  </span>
                  <span className="tnum font-black text-emerald-400">{fmtMoney(s.contributed_capital_irt, 'IRT', settings)}</span>
                </div>
                {s.national_id && (
                  <div className="font-mono text-[11px] text-[var(--text-muted)]" dir="ltr">ID: {s.national_id}</div>
                )}
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TAB 5: FISCAL YEAR CLOSING WITH ART. 140 COMMERCIAL CODE LEGAL RESERVE */}
      {tab === 'closing' && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          <form onSubmit={handleCloseFiscalYear} className="surface-card p-5 space-y-4 lg:col-span-5">
            <div className="flex items-center gap-2 text-sm font-black text-amber-400">
              <Landmark className="h-5 w-5" />
              بستن سال مالی و تخصیص اندوخته قانونی (ماده ۱۴۰)
            </div>
            <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
              با اجرای بستن دوره، تمامی حساب‌های درآمد (۴۱۰۰)، تسعیر ارز، بهای تمام‌شده (۵۱۰۰)، هزینه‌ها (۶۱۰۰) و مالیات (۶۵۰۰) بسته شده و مطابق <b>ماده ۱۴۰ لایحه قانون تجارت</b>، ۵٪ از سود خالص (تا سقف ۱۰٪ سرمایه ثبت‌شده) به <b>اندوخته قانونی (۳۱۵۰)</b> و باقی‌مانده به <b>سود انباشته (۳۲۰۰)</b> منتقل می‌شود.
            </p>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">عنوان سال / دوره مالی *</label>
              <input required value={fyLabel} onChange={(e) => setFyLabel(e.target.value)} className="input-field" />
            </div>
            <div>
              <label className="mb-1 block text-xs text-[var(--text-secondary)]">تاریخ اختتامیه (اختیاری — پیش‌فرض امروز)</label>
              <JalaliDatePicker value={fyDate} onChange={setFyDate} persianDigits={settings.persian_digits} placeholder="امروز" />
            </div>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input type="checkbox" checked={fyLegalReserve} onChange={(e) => setFyLegalReserve(e.target.checked)} className="accent-cyan-500" />
              تخصیص خودکار ۵٪ اندوخته قانونی (ماده ۱۴۰ قانون تجارت ← کد ۳۱۵۰)
            </label>
            <label className="flex items-center gap-2 text-xs cursor-pointer">
              <input type="checkbox" checked={fyLock} onChange={(e) => setFyLock(e.target.checked)} className="accent-amber-500" />
              فعال‌سازی خودکار قفل دوره مالی پس از ثبت سند اختتامیه
            </label>
            <button type="submit" disabled={closingNow} className="btn-primary w-full">
              <Lock className="h-4 w-4" />
              {closingNow ? 'در حال صدور سند اختتامیه...' : 'بستن سال مالی (۳۱۵۰ و ۳۲۰۰)'}
            </button>
          </form>

          <div className="surface-card p-5 space-y-3 lg:col-span-7">
            <h3 className="text-sm font-bold">تاریخچه دوره‌های مالی بسته‌شده</h3>
            {closings.length === 0 ? (
              <div className="py-10 text-center text-xs text-[var(--text-muted)]">
                هنوز سال مالی بسته‌نشده است.
              </div>
            ) : (
              <div className="space-y-3">
                {closings.map((c) => (
                  <div key={c.id} className="surface-inset p-4 space-y-2 text-xs">
                    <div className="flex items-center justify-between">
                      <span className="font-black text-sm">{c.fiscal_year_label}</span>
                      <span className="tnum text-[11px] text-[var(--text-muted)]">
                        تاریخ اختتامیه: {fmtDigits(c.jalali_closing_date, settings.persian_digits)}
                      </span>
                    </div>
                    <div className="grid grid-cols-2 gap-2 pt-1 sm:grid-cols-4 tnum">
                      <div>درآمد: <b className="text-emerald-400">{fmtMoney(c.total_revenue_irt, 'IRT', settings)}</b></div>
                      <div>هزینه‌ها: <b className="text-rose-400">{fmtMoney(c.total_expenses_irt + c.total_cogs_irt, 'IRT', settings)}</b></div>
                      <div>اندوخته (۳۱۵۰): <b className="text-amber-400">{fmtMoney(c.legal_reserve_irt ?? 0, 'IRT', settings)}</b></div>
                      <div>سود خالص: <b className="text-cyan-400">{fmtMoney(c.net_profit_irt, 'IRT', settings, true)}</b></div>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* New Standard 43 Revenue Contract Modal */}
      {contractModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setContractModal(false)}>
          <div className="surface-card animate-in max-h-[88vh] w-full max-w-xl overflow-y-auto p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">ثبت قرارداد مشتری — استاندارد حسابداری ۴۳ (IFRS 15)</h3>
              <button onClick={() => setContractModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateContract} className="space-y-3">
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <input required value={cCustomer} onChange={(e) => setCCustomer(e.target.value)} placeholder="نام مشتری / کارفرمای حقوقی *" className="input-field" />
                <input value={cNumber} onChange={(e) => setCNumber(e.target.value)} placeholder="شماره قرارداد (اختیاری)" className="input-field font-mono text-xs" dir="ltr" />
              </div>
              <input required value={cTitle} onChange={(e) => setCTitle(e.target.value)} placeholder="موضوع قرارداد *" className="input-field" />
              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <input value={cAdvance} onChange={(e) => setCAdvance(e.target.value)} placeholder="پیش‌دریافت اولیه — تومان (ثبت در ۲۱۶۰)" className="input-field tnum" dir="ltr" />
                <select value={cAccId} onChange={(e) => setCAccId(e.target.value)} className="input-field text-xs">
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.name}</option>
                  ))}
                </select>
              </div>

              <div className="space-y-2 pt-1">
                <div className="flex items-center justify-between text-xs font-bold text-[var(--text-secondary)]">
                  <span>تعهدات عملکردی و تخصیص قیمت (مراحل ۲ تا ۴ استاندارد ۴۳)</span>
                  <button
                    type="button"
                    onClick={() => setCObs([...cObs, { title: '', price: '', method: 'point_in_time' }])}
                    className="text-cyan-400 hover:underline cursor-pointer"
                  >
                    + افزودن تعهد
                  </button>
                </div>
                {cObs.map((ob, idx) => (
                  <div key={idx} className="grid grid-cols-12 gap-2">
                    <input
                      required
                      value={ob.title}
                      onChange={(e) => setCObs(cObs.map((x, i) => (i === idx ? { ...x, title: e.target.value } : x)))}
                      placeholder="عنوان تعهد عملکردی"
                      className="input-field col-span-5 !text-xs"
                    />
                    <input
                      required
                      value={ob.price}
                      onChange={(e) => setCObs(cObs.map((x, i) => (i === idx ? { ...x, price: e.target.value } : x)))}
                      placeholder="مبلغ (تومان)"
                      className="input-field col-span-4 !text-xs tnum"
                      dir="ltr"
                    />
                    <select
                      value={ob.method}
                      onChange={(e) =>
                        setCObs(cObs.map((x, i) => (i === idx ? { ...x, method: e.target.value as 'point_in_time' | 'over_time' } : x)))
                      }
                      className="input-field col-span-3 !text-[11px]"
                    >
                      <option value="point_in_time">مقطعی</option>
                      <option value="over_time">تدریجی</option>
                    </select>
                  </div>
                ))}
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setContractModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت قرارداد استاندارد ۴۳</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* New Shareholder Modal */}
      {shModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setShModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ثبت سهامدار جدید در دفتر سهام</h3>
            <form onSubmit={handleAddShareholder} className="space-y-3">
              <input required value={shName} onChange={(e) => setShName(e.target.value)} placeholder="نام شخص حقیقی یا حقوقی *" className="input-field" />
              <input value={shRole} onChange={(e) => setShRole(e.target.value)} placeholder="سمت در هیئت‌مدیره" className="input-field" />
              <div className="grid grid-cols-2 gap-2">
                <input required value={shPct} onChange={(e) => setShPct(e.target.value)} placeholder="درصد سهام (مثلاً 25) *" className="input-field tnum" dir="ltr" />
                <input required value={shCap} onChange={(e) => setShCap(e.target.value)} placeholder="سرمایه آورده (تومان) *" className="input-field tnum" dir="ltr" />
              </div>
              <input value={shNid} onChange={(e) => setShNid(e.target.value)} placeholder="کد ملی / شناسه ملی" className="input-field font-mono text-xs" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setShModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره سهامدار</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
