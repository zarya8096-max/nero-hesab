import React, { useEffect, useState } from 'react';
import {
  Building2,
  Calculator,
  CheckCircle2,
  CreditCard,
  Layers,
  Play,
  Plus,
  Printer,
  ShieldCheck,
  Trash2,
  UserPlus,
  Users,
  X,
} from 'lucide-react';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, toLatinDigits } from '../lib/format';
import type {
  CostCenterReportRow,
  Employee,
  IranValidationResult,
  PayrollItem,
  PayrollRun,
  StatutoryBenefitsResult,
} from '../lib/types';

export const CorporatePayrollPage: React.FC = () => {
  const { accounts, costCenters, settings, refreshAll, refreshTrigger, pushToast } = useApp();
  const [tab, setTab] = useState<'payroll' | 'cost_centers'>('payroll');
  const [employees, setEmployees] = useState<Employee[]>([]);
  const [runs, setRuns] = useState<PayrollRun[]>([]);
  const [ccReport, setCcReport] = useState<CostCenterReportRow[]>([]);

  // New Employee Modal
  const [empModal, setEmpModal] = useState(false);
  const [eName, setEName] = useState('');
  const [eRole, setERole] = useState('');
  const [eDept, setEDept] = useState('فنی و مهندسی');
  const [eCcId, setECcId] = useState('');
  const [eBase, setEBase] = useState('30000000');
  const [eHousing, setEHousing] = useState('2500000');
  const [eFood, setEFood] = useState('2200000');
  const [eKids, setEKids] = useState('0');
  const [eOther, setEOther] = useState('0');
  const [eSheba, setESheba] = useState('');
  const [shebaCheck, setShebaCheck] = useState<IranValidationResult | null>(null);

  // Statutory Eid Bonus & Severance Calculator (قانون کار)
  const [benSalary, setBenSalary] = useState('30000000');
  const [benDays, setBenDays] = useState('365');
  const [benYears, setBenYears] = useState('2');
  const [benResult, setBenResult] = useState<StatutoryBenefitsResult | null>(null);

  // Run Monthly Payroll Modal
  const [runModal, setRunModal] = useState(false);
  const [runMonth, setRunMonth] = useState('');
  const [payNow, setPayNow] = useState(false);
  const [runAccId, setRunAccId] = useState(accounts[0]?.id ?? '');
  const [running, setRunning] = useState(false);

  // Pay Posted Run Modal
  const [payRunTarget, setPayRunTarget] = useState<PayrollRun | null>(null);
  const [payRunAcc, setPayRunAcc] = useState(accounts[0]?.id ?? '');

  // Printable Payslip Modal
  const [payslip, setPayslip] = useState<{ run: PayrollRun; item: PayrollItem } | null>(null);

  // New Cost Center Modal
  const [ccModal, setCcModal] = useState(false);
  const [ccCode, setCcCode] = useState('');
  const [ccName, setCcName] = useState('');
  const [ccMgr, setCcMgr] = useState('');
  const [ccBudget, setCcBudget] = useState('150000000');
  const [ccColor, setCcColor] = useState('#6366F1');

  useEffect(() => {
    Promise.all([api.listEmployees(false), api.listPayrollRuns(), api.getCostCenterReport()])
      .then(([emps, r, rep]) => {
        setEmployees(emps);
        setRuns(r);
        setCcReport(rep);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    if (accounts.length > 0 && !runAccId) setRunAccId(accounts[0].id);
    if (accounts.length > 0 && !payRunAcc) setPayRunAcc(accounts[0].id);
  }, [accounts, runAccId, payRunAcc]);

  useEffect(() => {
    const clean = toLatinDigits(eSheba).replace(/[^0-9a-zA-Z]/g, '');
    if (clean.length < 24) {
      setShebaCheck(null);
      return;
    }
    const timer = setTimeout(async () => {
      try {
        setShebaCheck(await api.validateIran(clean, 'sheba'));
      } catch {
        setShebaCheck(null);
      }
    }, 180);
    return () => clearTimeout(timer);
  }, [eSheba]);

  const totalEstGross = employees.reduce((s, e) => s + e.est_gross_irt, 0);
  const totalEstNet = employees.reduce((s, e) => s + e.est_net_irt, 0);
  const totalEstIns = employees.reduce((s, e) => s + e.est_employee_insurance_irt + e.est_employer_insurance_irt, 0);
  const totalEstTax = employees.reduce((s, e) => s + e.est_tax_irt, 0);

  const handleCreateEmployee = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!eName.trim() || !eRole.trim()) return;
    try {
      await api.createEmployee({
        full_name: eName.trim(),
        role_title: eRole.trim(),
        department: eDept.trim() || 'عمومی',
        cost_center_id: eCcId || undefined,
        base_salary_irt: Number(toLatinDigits(eBase).replace(/,/g, '')) || 0,
        housing_allowance_irt: Number(toLatinDigits(eHousing).replace(/,/g, '')) || 0,
        food_allowance_irt: Number(toLatinDigits(eFood).replace(/,/g, '')) || 0,
        children_count: Number(toLatinDigits(eKids)) || 0,
        other_allowance_irt: Number(toLatinDigits(eOther).replace(/,/g, '')) || 0,
        bank_sheba: eSheba.trim() || undefined,
      });
      setEmpModal(false);
      setEName('');
      setERole('');
      setESheba('');
      pushToast('پرسنل جدید ثبت شد', eName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا در ثبت پرسنل', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    }
  };

  const handleRunPayroll = async (e: React.FormEvent) => {
    e.preventDefault();
    setRunning(true);
    try {
      const created = await api.runMonthlyPayroll({
        jalali_month: runMonth.trim() || undefined,
        pay_immediately: payNow,
        account_id: payNow ? runAccId : undefined,
      });
      setRunModal(false);
      pushToast(
        'لیست حقوق ماهانه صادر شد',
        `ماه ${created.jalali_month} • ${created.employee_count} پرسنل • سند دوطرفه ثبت شد`,
        'success'
      );
      await refreshAll();
    } catch (err) {
      pushToast('خطا در صدور لیست حقوق', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    } finally {
      setRunning(false);
    }
  };

  const handlePayRun = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payRunTarget || !payRunAcc) return;
    try {
      await api.payPayrollRun(payRunTarget.id, { account_id: payRunAcc });
      pushToast('پرداخت لیست حقوق ثبت شد', `ماه ${payRunTarget.jalali_month} از حساب شرکت تسویه شد`, 'success');
      setPayRunTarget(null);
      await refreshAll();
    } catch (err) {
      pushToast('خطا در پرداخت حقوق', err instanceof Error ? err.message : 'عملیات ناموفق بود', 'error');
    }
  };

  const handleCreateCostCenter = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!ccName.trim()) return;
    try {
      await api.createCostCenter({
        code: ccCode.trim() || undefined,
        name: ccName.trim(),
        manager_name: ccMgr.trim() || undefined,
        monthly_budget_irt: Number(toLatinDigits(ccBudget).replace(/,/g, '')) || 0,
        color: ccColor,
      });
      setCcModal(false);
      setCcCode('');
      setCcName('');
      setCcMgr('');
      pushToast('مرکز هزینه جدید ثبت شد', ccName.trim(), 'success');
      await refreshAll();
    } catch (err) {
      pushToast('خطا', err instanceof Error ? err.message : 'ساخت مرکز هزینه ناموفق بود', 'error');
    }
  };

  return (
    <div className="animate-in space-y-5 pb-10">
      {/* Top Tabs & Action Bar */}
      <div className="no-print surface-card flex flex-wrap items-center justify-between gap-3 p-4">
        <div className="flex gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          <button
            onClick={() => setTab('payroll')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'payroll' ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <Users className="h-3.5 w-3.5" />
            حقوق و دستمزد و پرسنل ({fmtDigits(employees.length, settings.persian_digits)})
          </button>
          <button
            onClick={() => setTab('cost_centers')}
            className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-bold cursor-pointer ${
              tab === 'cost_centers' ? 'bg-cyan-500 text-slate-950' : 'text-[var(--text-secondary)]'
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            مراکز هزینه و بودجه ({fmtDigits(costCenters.length, settings.persian_digits)})
          </button>
        </div>

        <div className="flex flex-wrap gap-2">
          {tab === 'payroll' ? (
            <>
              <button onClick={() => setEmpModal(true)} className="btn-ghost !py-2 !text-xs">
                <UserPlus className="h-4 w-4 text-cyan-400" />
                پرسنل جدید
              </button>
              <button onClick={() => setRunModal(true)} className="btn-primary !py-2 !text-xs">
                <Play className="h-4 w-4" />
                صدور لیست حقوق ماهانه
              </button>
            </>
          ) : (
            <button onClick={() => setCcModal(true)} className="btn-primary !py-2 !text-xs">
              <Plus className="h-4 w-4" />
              مرکز هزینه جدید
            </button>
          )}
        </div>
      </div>

      {/* TAB 1: IRANIAN PAYROLL ENGINE */}
      {tab === 'payroll' && (
        <div className="space-y-5">
          {/* Monthly Estimation KPI Strip */}
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">برآورد حقوق ناخالص ماهانه</div>
              <div className="tnum mt-1 text-lg font-black">{fmtMoney(totalEstGross, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">جمع بیمه تامین اجتماعی (۷٪ + ۲۳٪)</div>
              <div className="tnum mt-1 text-lg font-black text-amber-400">{fmtMoney(totalEstIns, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">مالیات حقوق پلکانی ماهانه</div>
              <div className="tnum mt-1 text-lg font-black text-rose-400">{fmtMoney(totalEstTax, 'IRT', settings)}</div>
            </div>
            <div className="surface-card p-4">
              <div className="text-[11px] text-[var(--text-muted)]">خالص پرداختی به پرسنل</div>
              <div className="tnum mt-1 text-lg font-black text-emerald-400">{fmtMoney(totalEstNet, 'IRT', settings)}</div>
            </div>
          </div>

          {/* Employee Directory */}
          <div className="surface-card overflow-hidden">
            <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">
              فهرست پرسنل فعال و محاسبه خودکار بیمه/مالیات ایران
            </div>
            <div className="overflow-x-auto">
              <table className="w-full text-right text-xs">
                <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                  <tr>
                    <th className="px-4 py-3">کد / نام و سمت</th>
                    <th className="px-4 py-3">مرکز هزینه</th>
                    <th className="px-4 py-3">حقوق ناخالص</th>
                    <th className="px-4 py-3">بیمه کارگر (۷٪)</th>
                    <th className="px-4 py-3">بیمه کارفرما (۲۳٪)</th>
                    <th className="px-4 py-3">مالیات حقوق</th>
                    <th className="px-4 py-3">خالص پرداختی</th>
                    <th className="px-4 py-3"></th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {employees.map((e) => (
                    <tr key={e.id} className="hover:bg-[var(--bg-surface-2)]/40">
                      <td className="px-4 py-3">
                        <div className="font-bold">{e.full_name}</div>
                        <div className="text-[11px] text-[var(--text-muted)]">
                          <span className="font-mono">{e.employee_code}</span> • {e.role_title}
                        </div>
                      </td>
                      <td className="px-4 py-3 text-[var(--text-secondary)]">{e.cost_center_name || e.department}</td>
                      <td className="tnum px-4 py-3 font-bold">{fmtMoney(e.est_gross_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 text-amber-400">{fmtMoney(e.est_employee_insurance_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 text-indigo-400">{fmtMoney(e.est_employer_insurance_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 text-rose-400">{fmtMoney(e.est_tax_irt, 'IRT', settings)}</td>
                      <td className="tnum px-4 py-3 font-black text-emerald-400">{fmtMoney(e.est_net_irt, 'IRT', settings)}</td>
                      <td className="px-4 py-3">
                        <button
                          onClick={async () => {
                            if (!confirm(`پرونده پرسنلی «${e.full_name}» غیرفعال شود؟`)) return;
                            try {
                              await api.deleteEmployee(e.id);
                              pushToast('پرسنل بایگانی شد', e.full_name, 'info');
                              await refreshAll();
                            } catch (err) {
                              pushToast('خطا', err instanceof Error ? err.message : 'ناموفق', 'error');
                            }
                          }}
                          className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </td>
                    </tr>
                  ))}
                  {employees.length === 0 && (
                    <tr>
                      <td colSpan={8} className="py-10 text-center text-[var(--text-muted)]">
                        هنوز پرسنلی تعریف نشده است؛ از دکمه «پرسنل جدید» اضافه کنید.
                      </td>
                    </tr>
                  )}
                </tbody>
              </table>
            </div>
          </div>

          {/* Historical Payroll Runs & Payslips */}
          <div className="surface-card p-5 space-y-4">
            <h3 className="text-sm font-bold">لیست‌های حقوق صادرشده و فیش‌های حقوقی قابل چاپ</h3>
            {runs.length === 0 ? (
              <div className="py-8 text-center text-xs text-[var(--text-muted)]">
                هنوز لیست حقوقی صادر نشده است. با دکمه «صدور لیست حقوق ماهانه» سند دوطرفه حقوق و فیش همه پرسنل به‌صورت خودکار ساخته می‌شود.
              </div>
            ) : (
              <div className="space-y-4">
                {runs.map((r) => (
                  <div key={r.id} className="surface-inset p-4 space-y-3">
                    <div className="flex flex-wrap items-center justify-between gap-3">
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-black">لیست حقوق ماه {fmtDigits(r.jalali_month, settings.persian_digits)}</span>
                          <span
                            className={`rounded-full px-2.5 py-0.5 text-[10px] font-bold ${
                              r.status === 'paid'
                                ? 'bg-emerald-500/15 text-emerald-400'
                                : 'bg-amber-500/15 text-amber-400'
                            }`}
                          >
                            {r.status === 'paid' ? '✓ پرداخت‌شده' : 'سند ثبت‌شده (در انتظار واریز)'}
                          </span>
                        </div>
                        <div className="mt-1 flex flex-wrap gap-4 text-[11px] text-[var(--text-secondary)] tnum">
                          <span>پرسنل: {fmtDigits(r.employee_count, settings.persian_digits)} نفر</span>
                          <span>خالص پرداختی: <b className="text-emerald-400">{fmtMoney(r.total_net_irt, 'IRT', settings)}</b></span>
                          <span>بیمه کل: {fmtMoney(r.total_employee_insurance_irt + r.total_employer_insurance_irt, 'IRT', settings)}</span>
                          <span>مالیات: {fmtMoney(r.total_tax_irt, 'IRT', settings)}</span>
                          <span>بهای کل شرکت: <b className="text-indigo-400">{fmtMoney(r.total_company_cost_irt, 'IRT', settings)}</b></span>
                        </div>
                      </div>
                      {r.status === 'posted' && (
                        <button onClick={() => setPayRunTarget(r)} className="btn-primary !py-1.5 !text-xs">
                          <CreditCard className="h-3.5 w-3.5" />
                          واریز و تسویه از بانک
                        </button>
                      )}
                    </div>

                    <div className="flex flex-wrap gap-2 pt-2 border-t border-[var(--border-subtle)]">
                      {r.items.map((it) => (
                        <button
                          key={it.id}
                          onClick={() => setPayslip({ run: r, item: it })}
                          className="flex items-center gap-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-[11px] hover:border-cyan-500/40 cursor-pointer"
                        >
                          <Printer className="h-3 w-3 text-cyan-400" />
                          <span className="font-bold">{it.employee_name}</span>
                          <span className="tnum text-emerald-400">{fmtMoney(it.net_salary_irt, 'IRT', settings)}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>

          {/* Statutory Eid Bonus & Severance Calculator (قانون کار + ماده ۹۱) */}
          <div className="surface-card p-5 space-y-4">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="flex items-center gap-2">
                <Calculator className="h-4 w-4 text-cyan-400" />
                <div>
                  <h3 className="text-sm font-bold">ماشین‌حساب عیدی و سنوات قانونی (قانون کار + سقف ۶۰ تا ۹۰ روز)</h3>
                  <p className="text-[11px] text-[var(--text-muted)]">
                    محاسبه دقیق عیدی مشمول سقف قانونی، مالیات ۱۰٪ مازاد بر معافیت ماده ۹۱ و ذخیره سنوات معاف از مالیات
                  </p>
                </div>
              </div>
              <button
                type="button"
                onClick={async () => {
                  try {
                    const res = await api.calculateStatutoryBenefits({
                      monthly_base_salary_irt: Number(toLatinDigits(benSalary).replace(/,/g, '')) || 0,
                      days_worked_in_year: Number(toLatinDigits(benDays)) || 365,
                      years_of_service: Number(toLatinDigits(benYears)) || 0,
                    });
                    setBenResult(res);
                  } catch (err) {
                    pushToast('خطا در محاسبه', err instanceof Error ? err.message : 'ناموفق', 'error');
                  }
                }}
                className="btn-primary !py-1.5 !text-xs"
              >
                <Calculator className="h-3.5 w-3.5" />
                محاسبه دقیق عیدی و سنوات
              </button>
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
              <div>
                <label className="mb-1 block text-[11px] text-[var(--text-muted)]">حقوق پایه ماهانه (تومان)</label>
                <input value={benSalary} onChange={(e) => setBenSalary(e.target.value)} className="input-field tnum !text-xs font-bold" dir="ltr" />
              </div>
              <div>
                <label className="mb-1 block text-[11px] text-[var(--text-muted)]">روزهای کارکرد سال جاری</label>
                <input value={benDays} onChange={(e) => setBenDays(e.target.value)} className="input-field tnum !text-xs" dir="ltr" />
              </div>
              <div>
                <label className="mb-1 block text-[11px] text-[var(--text-muted)]">سابقه سنوات قبلی (سال)</label>
                <input value={benYears} onChange={(e) => setBenYears(e.target.value)} className="input-field tnum !text-xs" dir="ltr" />
              </div>
            </div>

            {benResult && (
              <div className="grid grid-cols-2 gap-3 sm:grid-cols-5">
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">سقف قانونی عیدی</div>
                  <div className="tnum mt-1 text-xs font-bold">{fmtMoney(benResult.eid_statutory_cap_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">مالیات عیدی (ماده ۹۱)</div>
                  <div className="tnum mt-1 text-xs font-bold text-rose-400">{fmtMoney(benResult.eid_tax_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">خالص عیدی پرداختی</div>
                  <div className="tnum mt-1 text-xs font-black text-emerald-400">{fmtMoney(benResult.eid_net_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">سنوات سال جاری (معاف)</div>
                  <div className="tnum mt-1 text-xs font-black text-cyan-400">{fmtMoney(benResult.annual_severance_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">جمع سنوات انباشته کل</div>
                  <div className="tnum mt-1 text-xs font-black text-indigo-400">{fmtMoney(benResult.total_accrued_severance_irt, 'IRT', settings)}</div>
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 2: COST CENTERS & DEPARTMENTAL P&L */}
      {tab === 'cost_centers' && (
        <div className="surface-card overflow-hidden">
          <div className="border-b border-[var(--border-subtle)] px-5 py-3.5 text-sm font-bold">
            گزارش عملکرد و انحراف بودجه مراکز هزینه (ماه جاری)
          </div>
          <div className="overflow-x-auto">
            <table className="w-full text-right text-xs">
              <thead className="bg-[var(--bg-surface-2)] text-[11px] text-[var(--text-muted)]">
                <tr>
                  <th className="px-4 py-3">کد / مرکز هزینه</th>
                  <th className="px-4 py-3">مدیر واحد</th>
                  <th className="px-4 py-3">درآمد منتسب</th>
                  <th className="px-4 py-3">هزینه عملیاتی</th>
                  <th className="px-4 py-3">حقوق و بیمه واحد</th>
                  <th className="px-4 py-3">جمع کل هزینه</th>
                  <th className="px-4 py-3">بودجه ماهانه</th>
                  <th className="px-4 py-3">مصرف بودجه</th>
                  <th className="px-4 py-3"></th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {ccReport.map((cc) => (
                  <tr key={cc.cost_center_id} className="hover:bg-[var(--bg-surface-2)]/40">
                    <td className="px-4 py-3">
                      <div className="flex items-center gap-2">
                        <span className="h-2.5 w-2.5 rounded-full" style={{ backgroundColor: cc.color }} />
                        <span className="font-bold">{cc.name}</span>
                      </div>
                      <div className="font-mono text-[10px] text-[var(--text-muted)]" dir="ltr">{cc.code}</div>
                    </td>
                    <td className="px-4 py-3 text-[var(--text-secondary)]">{cc.manager_name || '—'}</td>
                    <td className="tnum px-4 py-3 text-emerald-400 font-bold">{fmtMoney(cc.revenue_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3">{fmtMoney(cc.expenses_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3 text-indigo-400">{fmtMoney(cc.payroll_cost_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3 font-black">{fmtMoney(cc.total_cost_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3">{fmtMoney(cc.monthly_budget_irt, 'IRT', settings)}</td>
                    <td className="tnum px-4 py-3">
                      <span
                        className={`rounded-full px-2 py-0.5 text-[10px] font-bold ${
                          cc.budget_utilization_percent >= 100
                            ? 'bg-rose-500/15 text-rose-400'
                            : cc.budget_utilization_percent >= 80
                            ? 'bg-amber-500/15 text-amber-400'
                            : 'bg-emerald-500/15 text-emerald-400'
                        }`}
                      >
                        {fmtDigits(cc.budget_utilization_percent, settings.persian_digits)}٪
                      </span>
                    </td>
                    <td className="px-4 py-3">
                      <button
                        onClick={async () => {
                          if (!confirm(`مرکز هزینه «${cc.name}» غیرفعال شود؟`)) return;
                          await api.deleteCostCenter(cc.cost_center_id);
                          pushToast('مرکز هزینه غیرفعال شد', cc.name, 'info');
                          await refreshAll();
                        }}
                        className="text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                      >
                        <Trash2 className="h-3.5 w-3.5" />
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* New Employee Modal */}
      {empModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setEmpModal(false)}>
          <div className="surface-card animate-in w-full max-w-lg p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-black">ثبت پرونده پرسنل جدید (بیمه ۷٪/۲۳٪ و مالیات پلکانی)</h3>
              <button onClick={() => setEmpModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handleCreateEmployee} className="space-y-3">
              <div className="grid grid-cols-2 gap-2.5">
                <input required value={eName} onChange={(e) => setEName(e.target.value)} placeholder="نام و نام خانوادگی *" className="input-field" />
                <input required value={eRole} onChange={(e) => setERole(e.target.value)} placeholder="سمت شغلی *" className="input-field" />
              </div>
              <div className="grid grid-cols-2 gap-2.5">
                <input value={eDept} onChange={(e) => setEDept(e.target.value)} placeholder="دپارتمان" className="input-field" />
                <select value={eCcId} onChange={(e) => setECcId(e.target.value)} className="input-field text-xs">
                  <option value="">مرکز هزینه مرتبط (اختیاری)</option>
                  {costCenters.map((c) => <option key={c.id} value={c.id}>{c.code} — {c.name}</option>)}
                </select>
              </div>
              <div className="grid grid-cols-3 gap-2">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">حقوق پایه (تومان) *</label>
                  <input required value={eBase} onChange={(e) => setEBase(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">حق مسکن</label>
                  <input value={eHousing} onChange={(e) => setEHousing(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">بن خواربار</label>
                  <input value={eFood} onChange={(e) => setEFood(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>
              <div className="grid grid-cols-2 gap-2.5">
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">تعداد فرزند (حق اولاد)</label>
                  <input value={eKids} onChange={(e) => setEKids(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
                <div>
                  <label className="mb-1 block text-[11px] text-[var(--text-muted)]">سایر مزایا / حق جذب (تومان)</label>
                  <input value={eOther} onChange={(e) => setEOther(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>
              <div>
                <input value={eSheba} onChange={(e) => setESheba(e.target.value)} placeholder="شماره شبا (IR... — اختیاری)" className="input-field font-mono text-xs" dir="ltr" />
                {shebaCheck && (
                  <div className={`mt-1 flex items-center gap-1 text-[10px] font-bold ${shebaCheck.valid ? 'text-emerald-400' : 'text-rose-400'}`}>
                    <ShieldCheck className="h-3 w-3 shrink-0" />
                    <span>{shebaCheck.message_fa}</span>
                  </div>
                )}
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setEmpModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت پرسنل</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Run Monthly Payroll Modal */}
      {runModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setRunModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">صدور لیست حقوق ماهانه و ثبت سند دوطرفه</h3>
            <p className="text-xs text-[var(--text-secondary)]">
              برای {fmtDigits(employees.length, settings.persian_digits)} پرسنل فعال، فیش حقوقی (بیمه ۷٪/۲۳٪ و مالیات پلکانی) محاسبه و سند تراز دفترکل (`6300`/`6310` در برابر `2120`/`2130`/`2140`) ثبت می‌شود.
            </p>
            <form onSubmit={handleRunPayroll} className="space-y-3">
              <input
                value={runMonth}
                onChange={(e) => setRunMonth(e.target.value)}
                placeholder="ماه شمسی (مثلاً 1405/09 — خالی = ماه جاری)"
                className="input-field tnum"
                dir="ltr"
              />
              <label className="flex items-center gap-2 text-xs cursor-pointer">
                <input type="checkbox" checked={payNow} onChange={(e) => setPayNow(e.target.checked)} className="accent-cyan-500" />
                پرداخت فوری خالص حقوق از حساب بانکی شرکت در همین لحظه
              </label>
              {payNow && (
                <select value={runAccId} onChange={(e) => setRunAccId(e.target.value)} className="input-field text-xs">
                  {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
                </select>
              )}
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setRunModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" disabled={running} className="btn-primary">
                  <CheckCircle2 className="h-4 w-4" />
                  {running ? 'در حال صدور...' : 'صدور لیست و سند حقوق'}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Pay Posted Payroll Run Modal */}
      {payRunTarget && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setPayRunTarget(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">واریز و تسویه لیست حقوق ماه {payRunTarget.jalali_month}</h3>
            <div className="rounded-xl bg-emerald-500/10 p-3 text-xs text-emerald-400 tnum font-bold">
              مبلغ خالص قابل واریز: {fmtMoney(payRunTarget.total_net_irt, 'IRT', settings)}
            </div>
            <form onSubmit={handlePayRun} className="space-y-3">
              <select value={payRunAcc} onChange={(e) => setPayRunAcc(e.target.value)} className="input-field text-xs">
                {accounts.map((a) => <option key={a.id} value={a.id}>{a.name}</option>)}
              </select>
              <div className="flex justify-end gap-2">
                <button type="button" onClick={() => setPayRunTarget(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">تایید پرداخت و ثبت سند</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* New Cost Center Modal */}
      {ccModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setCcModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <h3 className="text-sm font-black">ایجاد مرکز هزینه / دپارتمان جدید</h3>
            <form onSubmit={handleCreateCostCenter} className="space-y-3">
              <div className="grid grid-cols-3 gap-2">
                <input value={ccCode} onChange={(e) => setCcCode(e.target.value)} placeholder="کد (CC-500)" className="input-field font-mono text-xs" dir="ltr" />
                <input required value={ccName} onChange={(e) => setCcName(e.target.value)} placeholder="نام واحد / مرکز هزینه *" className="input-field col-span-2" />
              </div>
              <input value={ccMgr} onChange={(e) => setCcMgr(e.target.value)} placeholder="نام مدیر مسئول (اختیاری)" className="input-field" />
              <div>
                <label className="mb-1 block text-[11px] text-[var(--text-muted)]">بودجه ماهانه (تومان)</label>
                <input value={ccBudget} onChange={(e) => setCcBudget(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
              </div>
              <div className="flex items-center gap-2">
                {['#6366F1', '#06B6D4', '#10B981', '#F59E0B', '#EC4899', '#8B5CF6'].map((col) => (
                  <button
                    key={col}
                    type="button"
                    onClick={() => setCcColor(col)}
                    className={`h-6 w-6 rounded-full cursor-pointer ${ccColor === col ? 'ring-2 ring-white scale-110' : 'opacity-70'}`}
                    style={{ backgroundColor: col }}
                  />
                ))}
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setCcModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ذخیره مرکز هزینه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Printable Persian Payslip Modal */}
      {payslip && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm" onClick={() => setPayslip(null)}>
          <div className="surface-card animate-in w-full max-w-lg p-6 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-3">
              <div className="flex items-center gap-2">
                <Building2 className="h-5 w-5 text-cyan-400" />
                <div>
                  <div className="text-sm font-black">{settings.business_name}</div>
                  <div className="text-[11px] text-[var(--text-muted)]">فیش حقوقی رسمی — دوره {fmtDigits(payslip.run.jalali_month, settings.persian_digits)}</div>
                </div>
              </div>
              <button onClick={() => setPayslip(null)} className="no-print cursor-pointer"><X className="h-4 w-4" /></button>
            </div>

            <div className="grid grid-cols-2 gap-2 rounded-xl bg-[var(--bg-surface-2)] p-3 text-xs">
              <div>نام و نام خانوادگی: <b>{payslip.item.employee_name}</b></div>
              <div>کد پرسنلی: <b className="font-mono">{payslip.item.employee_code}</b></div>
              <div>سمت شغلی: <b>{payslip.item.role_title}</b></div>
              <div>دپارتمان: <b>{payslip.item.department}</b></div>
            </div>

            <div className="grid grid-cols-2 gap-4 text-xs">
              <div className="space-y-2 rounded-xl border border-emerald-500/25 bg-emerald-500/5 p-3">
                <div className="font-bold text-emerald-400">مزایا و پرداختنی‌ها</div>
                <div className="flex justify-between"><span>حقوق پایه:</span><b className="tnum">{fmtMoney(payslip.item.base_salary_irt, 'IRT', settings)}</b></div>
                <div className="flex justify-between"><span>مزایا (مسکن/بن/اولاد):</span><b className="tnum">{fmtMoney(payslip.item.allowances_irt, 'IRT', settings)}</b></div>
                {payslip.item.overtime_bonus_irt > 0 && (
                  <div className="flex justify-between"><span>اضافه‌کاری / پاداش:</span><b className="tnum">{fmtMoney(payslip.item.overtime_bonus_irt, 'IRT', settings)}</b></div>
                )}
                <div className="flex justify-between border-t border-emerald-500/20 pt-2 font-black">
                  <span>جمع ناخالص:</span>
                  <span className="tnum">{fmtMoney(payslip.item.gross_salary_irt, 'IRT', settings)}</span>
                </div>
              </div>

              <div className="space-y-2 rounded-xl border border-rose-500/25 bg-rose-500/5 p-3">
                <div className="font-bold text-rose-400">کسورات قانونی</div>
                <div className="flex justify-between"><span>بیمه سهم کارگر (۷٪):</span><b className="tnum">{fmtMoney(payslip.item.employee_insurance_irt, 'IRT', settings)}</b></div>
                <div className="flex justify-between"><span>مالیات حقوق:</span><b className="tnum">{fmtMoney(payslip.item.income_tax_irt, 'IRT', settings)}</b></div>
                {payslip.item.other_deductions_irt > 0 && (
                  <div className="flex justify-between"><span>سایر کسورات:</span><b className="tnum">{fmtMoney(payslip.item.other_deductions_irt, 'IRT', settings)}</b></div>
                )}
                <div className="flex justify-between border-t border-rose-500/20 pt-2 text-[11px] text-[var(--text-muted)]">
                  <span>بیمه سهم کارفرما (۲۳٪):</span>
                  <span className="tnum">{fmtMoney(payslip.item.employer_insurance_irt, 'IRT', settings)}</span>
                </div>
              </div>
            </div>

            <div className="flex items-center justify-between rounded-xl bg-gradient-to-l from-cyan-500/15 to-indigo-500/15 border border-cyan-500/30 p-4">
              <span className="text-sm font-black">خالص قابل پرداخت به پرسنل:</span>
              <span className="tnum text-lg font-black text-emerald-400">
                {fmtMoney(payslip.item.net_salary_irt, 'IRT', settings)}
              </span>
            </div>

            <div className="no-print flex justify-end gap-2">
              <button onClick={() => setPayslip(null)} className="btn-ghost !text-xs">بستن</button>
              <button onClick={() => window.print()} className="btn-primary !text-xs">
                <Printer className="h-3.5 w-3.5" />
                چاپ فیش حقوقی
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
};
