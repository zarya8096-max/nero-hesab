import React, { useEffect, useState } from 'react';
import {
  Briefcase,
  Calculator,
  Check,
  CheckCircle2,
  Clock,
  Eye,
  FileText,
  Mail,
  Phone,
  Play,
  Plus,
  Send,
  Square,
  Trash2,
  TrendingUp,
  Users,
  X,
} from 'lucide-react';
import { FreelanceEstimator } from '../components/FreelanceEstimator';
import { InvoicePreviewModal } from '../components/InvoicePreviewModal';
import { JalaliDatePicker } from '../components/JalaliDatePicker';
import { api } from '../lib/api';
import { useApp } from '../lib/AppContext';
import { fmtDigits, fmtMoney, INVOICE_STATUS_META, PROJECT_STATUS_META, toLatinDigits } from '../lib/format';
import type { FreelanceArt131TaxReport, Invoice, Project, ProjectMilestone, ProjectProfitability } from '../lib/types';

export const FreelancePage: React.FC = () => {
  const {
    accounts,
    clients,
    projects,
    settings,
    activeTimer,
    startProjectTimer,
    stopProjectTimer,
    refreshAll,
    refreshTrigger,
    pushToast,
  } = useApp();
  const [tab, setTab] = useState<'projects' | 'invoices' | 'clients' | 'estimator' | 'profitability'>('projects');
  const [invoices, setInvoices] = useState<Invoice[]>([]);
  const [milestones, setMilestones] = useState<ProjectMilestone[]>([]);
  const [profitability, setProfitability] = useState<ProjectProfitability[]>([]);
  const [art131Tax, setArt131Tax] = useState<FreelanceArt131TaxReport | null>(null);
  const [customExemption, setCustomExemption] = useState('288000000');
  const [msAddFor, setMsAddFor] = useState<string | null>(null);
  const [msTitle, setMsTitle] = useState('');
  const [msAmt, setMsAmt] = useState('');
  const [previewInvoice, setPreviewInvoice] = useState<Invoice | null>(null);
  const [payingInvoice, setPayingInvoice] = useState<Invoice | null>(null);
  const [payAccountId, setPayAccountId] = useState('');
  const [payAmount, setPayAmount] = useState('');

  // Create Modals
  const [clientModal, setClientModal] = useState(false);
  const [projectModal, setProjectModal] = useState(false);
  const [invoiceModal, setInvoiceModal] = useState(false);

  // Client form
  const [cName, setCName] = useState('');
  const [cCompany, setCCompany] = useState('');
  const [cPhone, setCPhone] = useState('');
  const [cEmail, setCEmail] = useState('');
  const [cTelegram, setCTelegram] = useState('');

  // Project form
  const [pClientId, setPClientId] = useState('');
  const [pTitle, setPTitle] = useState('');
  const [pAmount, setPAmount] = useState('');
  const [pCurrency, setPCurrency] = useState('IRT');
  const [pDue, setPDue] = useState('');
  const [pDesc, setPDesc] = useState('');

  // Invoice form
  const [iClientId, setIClientId] = useState('');
  const [iProjectId, setIProjectId] = useState('');
  const [iTitle, setITitle] = useState('');
  const [iCurrency, setICurrency] = useState('IRT');
  const [iDiscount, setIDiscount] = useState('0');
  const [iItems, setIItems] = useState([{ description: '', quantity: '1', unit_price: '' }]);

  useEffect(() => {
    Promise.all([api.listInvoices(), api.listMilestones(), api.projectProfitability(), api.getFreelanceArt131Tax()])
      .then(([invs, ms, prof, tax]) => {
        setInvoices(invs);
        setMilestones(ms);
        setProfitability(prof);
        setArt131Tax(tax);
      })
      .catch(() => {});
  }, [refreshTrigger]);

  useEffect(() => {
    if (clients.length > 0 && !pClientId) setPClientId(clients[0].id);
    if (clients.length > 0 && !iClientId) setIClientId(clients[0].id);
    if (accounts.length > 0 && !payAccountId) setPayAccountId(accounts[0].id);
  }, [clients, accounts, pClientId, iClientId, payAccountId]);

  const updateProjectProgress = async (p: Project, progress: number) => {
    const status = progress >= 100 ? 'completed' : p.status === 'completed' ? 'active' : p.status;
    await api.updateProject(p.id, { progress, status });
    await refreshAll();
  };

  const handleCreateClient = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createClient({
      name: cName.trim(),
      company: cCompany.trim() || undefined,
      phone: cPhone.trim() || undefined,
      email: cEmail.trim() || undefined,
      telegram: cTelegram.trim() || undefined,
    });
    setClientModal(false);
    setCName('');
    setCCompany('');
    setCPhone('');
    setCEmail('');
    setCTelegram('');
    pushToast('کارفرمای جدید ثبت شد', cName, 'success');
    await refreshAll();
  };

  const handleCreateProject = async (e: React.FormEvent) => {
    e.preventDefault();
    await api.createProject({
      client_id: pClientId,
      title: pTitle.trim(),
      description: pDesc.trim() || undefined,
      contract_amount: Number(toLatinDigits(pAmount).replace(/,/g, '')) || 0,
      currency: pCurrency,
      due_date: pDue.trim() || undefined,
    });
    setProjectModal(false);
    setPTitle('');
    setPAmount('');
    setPDesc('');
    setPDue('');
    pushToast('پروژه جدید ایجاد شد', pTitle, 'success');
    await refreshAll();
  };

  const handleCreateInvoice = async (e: React.FormEvent) => {
    e.preventDefault();
    const cleanItems = iItems
      .filter((it) => it.description.trim() && Number(toLatinDigits(it.unit_price).replace(/,/g, '')) > 0)
      .map((it) => ({
        description: it.description.trim(),
        quantity: Number(toLatinDigits(it.quantity)) || 1,
        unit_price: Number(toLatinDigits(it.unit_price).replace(/,/g, '')),
        total: 0,
      }));
    if (cleanItems.length === 0) return;
    await api.createInvoice({
      client_id: iClientId,
      project_id: iProjectId || undefined,
      title: iTitle.trim() || 'صورتحساب خدمات فریلنسری',
      currency: iCurrency,
      discount: Number(toLatinDigits(iDiscount).replace(/,/g, '')) || 0,
      items: cleanItems,
    });
    setInvoiceModal(false);
    setITitle('');
    setIDiscount('0');
    setIItems([{ description: '', quantity: '1', unit_price: '' }]);
    pushToast('صورتحساب صادر شد', 'از تب صورتحساب‌ها می‌توانید نسخه چاپی PDF بگیرید', 'success');
    await refreshAll();
  };

  const handlePayInvoice = async (e: React.FormEvent) => {
    e.preventDefault();
    if (!payingInvoice || !payAccountId) return;
    const amt = Number(toLatinDigits(payAmount).replace(/,/g, '')) || payingInvoice.remaining_amount;
    await api.payInvoice(payingInvoice.id, { account_id: payAccountId, amount: amt });
    pushToast('پرداخت فاکتور ثبت شد', `تراکنش درآمد به‌صورت خودکار به حساب انتخابی واریز شد`, 'success');
    setPayingInvoice(null);
    setPreviewInvoice(null);
    await refreshAll();
  };

  return (
    <div className="animate-in space-y-5 pb-8">
      {/* Top Tabs & Primary Actions */}
      <div className="surface-card flex flex-wrap items-center justify-between gap-4 p-4">
        <div className="flex flex-wrap items-center gap-1.5 rounded-xl bg-[var(--bg-surface-2)] p-1">
          {[
            { id: 'projects' as const, label: 'پروژه‌ها و فازها', icon: Briefcase, count: projects.length },
            { id: 'invoices' as const, label: 'صورتحساب و فاکتور', icon: FileText, count: invoices.length },
            { id: 'clients' as const, label: 'کارفرمایان', icon: Users, count: clients.length },
            { id: 'estimator' as const, label: 'محاسبه‌گر نرخ و قیمت', icon: Calculator, count: undefined },
            { id: 'profitability' as const, label: 'سودآوری و مالیات', icon: TrendingUp, count: undefined },
          ].map((t) => {
            const Icon = t.icon;
            return (
              <button
                key={t.id}
                onClick={() => setTab(t.id)}
                className={`flex items-center gap-2 rounded-lg px-3.5 py-2 text-xs font-semibold transition cursor-pointer ${
                  tab === t.id
                    ? 'bg-indigo-500 text-white shadow-sm'
                    : 'text-[var(--text-secondary)] hover:text-[var(--text-primary)]'
                }`}
              >
                <Icon className="h-3.5 w-3.5" />
                <span>{t.label}</span>
                {t.count !== undefined && (
                  <span className="tnum rounded-full bg-black/20 px-1.5 py-0.5 text-[10px]">
                    {fmtDigits(t.count, settings.persian_digits)}
                  </span>
                )}
              </button>
            );
          })}
        </div>

        <div className="flex items-center gap-2">
          {tab === 'clients' && (
            <button onClick={() => setClientModal(true)} className="btn-primary !text-xs">
              <Plus className="h-4 w-4" />
              کارفرمای جدید
            </button>
          )}
          {tab === 'projects' && (
            <button onClick={() => setProjectModal(true)} className="btn-primary !text-xs">
              <Plus className="h-4 w-4" />
              پروژه جدید
            </button>
          )}
          {tab === 'invoices' && (
            <button onClick={() => setInvoiceModal(true)} className="btn-primary !text-xs">
              <Plus className="h-4 w-4" />
              صدور صورتحساب جدید
            </button>
          )}
        </div>
      </div>

      {/* ESTIMATOR TAB */}
      {tab === 'estimator' && <FreelanceEstimator />}

      {/* PROFITABILITY & TAX RESERVE TAB */}
      {tab === 'profitability' && (
        <div className="space-y-4">
          <div className="grid grid-cols-1 gap-4 sm:grid-cols-3">
            <div className="surface-card p-5">
              <div className="text-xs text-[var(--text-muted)]">مجموع درآمد دریافتی پروژه‌ها</div>
              <div className="tnum mt-1.5 text-2xl font-black text-emerald-400">
                {fmtMoney(profitability.reduce((s, p) => s + p.received_irt, 0), 'IRT', settings)}
              </div>
            </div>
            <div className="surface-card p-5">
              <div className="text-xs text-[var(--text-muted)]">مجموع سود خالص (پس از هزینه مستقیم)</div>
              <div className="tnum mt-1.5 text-2xl font-black text-indigo-400">
                {fmtMoney(profitability.reduce((s, p) => s + p.net_profit_irt, 0), 'IRT', settings)}
              </div>
            </div>
            <div className="surface-card p-5">
              <div className="text-xs text-[var(--text-muted)]">پیشنهاد ذخیره مالیات و بیمه (۱۰٪ سود)</div>
              <div className="tnum mt-1.5 text-2xl font-black text-amber-400">
                {fmtMoney(Math.max(0, profitability.reduce((s, p) => s + p.net_profit_irt, 0) * 0.1), 'IRT', settings)}
              </div>
            </div>
          </div>

          <div className="surface-card overflow-x-auto">
            <table className="w-full text-right text-xs">
              <thead className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/60 text-[11px] text-[var(--text-muted)]">
                <tr>
                  <th className="px-4 py-3">پروژه / کارفرما</th>
                  <th className="px-4 py-3">قرارداد</th>
                  <th className="px-4 py-3">دریافتی</th>
                  <th className="px-4 py-3">هزینه مستقیم</th>
                  <th className="px-4 py-3">سود خالص</th>
                  <th className="px-4 py-3">نرخ ساعتی واقعی</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {profitability.map((pr) => (
                  <tr key={pr.project_id} className="hover:bg-[var(--bg-surface-2)]/40">
                    <td className="px-4 py-3">
                      <div className="font-bold">{pr.project_title}</div>
                      <div className="text-[11px] text-[var(--text-muted)]">{pr.client_name}</div>
                    </td>
                    <td className="px-4 py-3 tnum">{fmtMoney(pr.contract_irt, 'IRT', settings)}</td>
                    <td className="px-4 py-3 tnum font-bold text-emerald-400">{fmtMoney(pr.received_irt, 'IRT', settings)}</td>
                    <td className="px-4 py-3 tnum text-rose-400">{fmtMoney(pr.direct_expenses_irt, 'IRT', settings)}</td>
                    <td className="px-4 py-3 tnum font-black" style={{ color: 'var(--accent-hover)' }}>
                      {fmtMoney(pr.net_profit_irt, 'IRT', settings)}
                      <span className="mr-1.5 text-[10px] font-normal text-[var(--text-muted)]">
                        ({fmtDigits(pr.profit_margin_percent, settings.persian_digits)}٪)
                      </span>
                    </td>
                    <td className="px-4 py-3 tnum">
                      {pr.logged_hours > 0
                        ? `${fmtMoney(pr.effective_hourly_irt, 'IRT', settings)} / ساعت`
                        : '—'}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {/* v4.0 Direct Taxes Act Art. 131 & Art. 101 Freelance Annual Progressive Tax Estimator */}
          {art131Tax && (
            <div className="surface-card p-5 space-y-4">
              <div className="flex flex-wrap items-center justify-between gap-3">
                <div>
                  <h3 className="text-sm font-black">
                    برآورد مالیات عملکرد سالانه فریلنسری — ماده ۱۳۱ و معافیت ماده ۱۰۱ ق.م.م ({fmtDigits(art131Tax.jalali_year, settings.persian_digits)})
                  </h3>
                  <p className="text-[11px] text-[var(--text-muted)]">
                    محاسبه خودکار پلکانی ۱۵٪ / ۲۰٪ / ۲۵٪ بر اساس سود خالص دفتر امسال پس از کسر هزینه‌های قابل قبول و معافیت سالانه.
                  </p>
                </div>
                <div className="flex items-center gap-2">
                  <input
                    value={customExemption}
                    onChange={(e) => setCustomExemption(e.target.value)}
                    placeholder="سقف معافیت ماده ۱۰۱"
                    className="input-field !w-44 !py-1.5 !text-xs tnum"
                    dir="ltr"
                  />
                  <button
                    type="button"
                    onClick={async () => {
                      const ex = Number(toLatinDigits(customExemption).replace(/,/g, '')) || 0;
                      const updated = await api.getFreelanceArt131Tax(undefined, ex);
                      setArt131Tax(updated);
                    }}
                    className="btn-ghost !py-1.5 !text-xs"
                  >
                    بروزرسانی محاسبه
                  </button>
                </div>
              </div>

              <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">سود خالص سالانه</div>
                  <div className="tnum mt-1 text-sm font-black">{fmtMoney(art131Tax.net_taxable_profit_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">مازاد مشمول مالیات</div>
                  <div className="tnum mt-1 text-sm font-black">{fmtMoney(art131Tax.taxable_base_irt, 'IRT', settings)}</div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">کل مالیات برآوردی سال</div>
                  <div className="tnum mt-1 text-sm font-black text-amber-500">
                    {fmtMoney(art131Tax.estimated_annual_tax_irt, 'IRT', settings)}{' '}
                    <span className="text-[10px] opacity-80">({fmtDigits(art131Tax.effective_rate_pct, settings.persian_digits)}٪)</span>
                  </div>
                </div>
                <div className="surface-inset p-3">
                  <div className="text-[10px] text-[var(--text-muted)]">ذخیره ماهانه پیشنهادی</div>
                  <div className="tnum mt-1 text-sm font-black text-emerald-500">
                    {fmtMoney(art131Tax.recommended_monthly_reserve_irt, 'IRT', settings)}
                  </div>
                </div>
              </div>

              <div className="space-y-1.5">
                {art131Tax.brackets.map((b) => (
                  <div key={b.label} className="flex flex-wrap items-center justify-between gap-2 rounded-xl bg-[var(--bg-surface-2)] px-3 py-2 text-xs">
                    <span>{b.label}</span>
                    <div className="tnum flex items-center gap-3">
                      <span className="text-[var(--text-muted)]">پایه پله: {fmtMoney(b.bracket_amount_irt, 'IRT', settings)}</span>
                      <span className="font-bold text-amber-500">مالیات ({fmtDigits(b.rate_pct, settings.persian_digits)}٪): {fmtMoney(b.tax_irt, 'IRT', settings)}</span>
                    </div>
                  </div>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {/* PROJECTS TAB */}
      {tab === 'projects' && (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {projects.map((p) => {
            const st = PROJECT_STATUS_META[p.status] ?? PROJECT_STATUS_META.active;
            const paidPct = p.contract_amount > 0 ? Math.min(100, Math.round((p.received_amount / p.contract_amount) * 100)) : 0;
            return (
              <div key={p.id} className="surface-card surface-card-hover p-5 space-y-4">
                <div className="flex items-start justify-between gap-3">
                  <div>
                    <div className="flex items-center gap-2">
                      <h3 className="text-sm font-bold">{p.title}</h3>
                      <span
                        className="rounded-full px-2.5 py-0.5 text-[10px] font-bold"
                        style={{ backgroundColor: `${st.color}22`, color: st.color }}
                      >
                        {st.label}
                      </span>
                    </div>
                    <p className="mt-1 text-xs text-[var(--text-secondary)]">کارفرما: {p.client_name}</p>
                    {p.description && <p className="mt-1 text-[11px] text-[var(--text-muted)]">{p.description}</p>}
                  </div>
                  <div className="flex items-center gap-1.5 shrink-0">
                    <select
                      value={p.status}
                      onChange={async (e) => {
                        await api.updateProject(p.id, { status: e.target.value });
                        await refreshAll();
                      }}
                      className="input-field !w-auto !py-1 !text-[11px]"
                    >
                      <option value="lead">مذاکره</option>
                      <option value="active">در حال انجام</option>
                      <option value="review">بازبینی کارفرما</option>
                      <option value="completed">تکمیل شده</option>
                      <option value="paused">متوقف</option>
                    </select>
                    <button
                      type="button"
                      title="حذف پروژه"
                      onClick={async () => {
                        if (!confirm(`پروژه «${p.title}» حذف شود؟ (تراکنش‌های ثبت‌شده در دفتر حفظ می‌شوند)`)) return;
                        await api.deleteProject(p.id);
                        pushToast('پروژه حذف شد', p.title, 'info');
                        await refreshAll();
                      }}
                      className="p-1.5 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {/* Financial breakdown */}
                <div className="grid grid-cols-3 gap-2 rounded-xl bg-[var(--bg-surface-2)] p-3 text-center">
                  <div>
                    <div className="text-[10px] text-[var(--text-muted)]">مبلغ قرارداد</div>
                    <div className="tnum mt-0.5 text-xs font-extrabold">{fmtMoney(p.contract_amount, p.currency, settings)}</div>
                  </div>
                  <div>
                    <div className="text-[10px] text-[var(--text-muted)]">دریافتی ({fmtDigits(paidPct, settings.persian_digits)}٪)</div>
                    <div className="tnum mt-0.5 text-xs font-extrabold text-emerald-400">
                      {fmtMoney(p.received_amount, p.currency, settings)}
                    </div>
                  </div>
                  <div>
                    <div className="text-[10px] text-[var(--text-muted)]">مانده طلب</div>
                    <div className="tnum mt-0.5 text-xs font-extrabold text-amber-400">
                      {fmtMoney(p.remaining_amount, p.currency, settings)}
                    </div>
                  </div>
                </div>

                {/* Progress Slider */}
                <div className="space-y-1.5">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="text-[var(--text-secondary)]">پیشرفت اجرا</span>
                    <span className="tnum font-bold text-indigo-400">{fmtDigits(p.progress, settings.persian_digits)}٪</span>
                  </div>
                  <input
                    type="range"
                    min={0}
                    max={100}
                    step={5}
                    value={p.progress}
                    onChange={(e) => updateProjectProgress(p, Number(e.target.value))}
                    className="w-full accent-indigo-500 cursor-pointer"
                  />
                </div>

                {/* Project Milestones / Payment Phases */}
                <div className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/50 p-3 space-y-2">
                  <div className="flex items-center justify-between text-[11px]">
                    <span className="font-bold text-[var(--text-secondary)]">فازها و مایلستون‌های پرداخت</span>
                    <button
                      onClick={() => {
                        setMsAddFor(msAddFor === p.id ? null : p.id);
                        setMsTitle('');
                        setMsAmt('');
                      }}
                      className="text-indigo-400 hover:text-indigo-300 font-semibold cursor-pointer"
                    >
                      + افزودن فاز
                    </button>
                  </div>
                  {milestones
                    .filter((m) => m.project_id === p.id)
                    .map((m) => (
                      <div key={m.id} className="flex items-center justify-between gap-2 rounded-lg bg-[var(--bg-surface)] px-2.5 py-1.5 text-[11px]">
                        <div className="min-w-0 flex items-center gap-1.5">
                          <span
                            className={`h-2 w-2 shrink-0 rounded-full ${
                              m.status === 'paid'
                                ? 'bg-emerald-400'
                                : m.status === 'delivered'
                                ? 'bg-sky-400'
                                : 'bg-amber-400'
                            }`}
                          />
                          <span className={`truncate ${m.status === 'paid' ? 'line-through text-[var(--text-muted)]' : 'font-medium'}`}>
                            {m.title}
                          </span>
                        </div>
                        <div className="flex items-center gap-1.5 shrink-0">
                          <span className="tnum font-bold">{fmtMoney(m.amount, m.currency, settings)}</span>
                          {m.status !== 'paid' && !m.invoice_id && (
                            <button
                              type="button"
                              title="صدور صورتحساب رسمی از این فاز"
                              onClick={async () => {
                                const inv = await api.convertMilestoneToInvoice(m.id);
                                pushToast('صورتحساب از فاز صادر شد', inv.invoice_number, 'success');
                                await refreshAll();
                                setPreviewInvoice(inv);
                              }}
                              className="inline-flex items-center gap-0.5 rounded-md bg-indigo-500/15 px-2 py-0.5 text-[10px] font-bold text-indigo-400 hover:bg-indigo-500 hover:text-white cursor-pointer"
                            >
                              <FileText className="h-3 w-3" />
                              فاکتور
                            </button>
                          )}
                          {m.status !== 'paid' ? (
                            <button
                              onClick={async () => {
                                const targetAcc =
                                  accounts.find((a) => a.currency === m.currency)?.id ?? accounts[0]?.id;
                                if (!targetAcc) return;
                                await api.payMilestone(m.id, { account_id: targetAcc });
                                pushToast('وجه فاز دریافت شد', `${m.title} به حساب واریز شد`, 'success');
                                await refreshAll();
                              }}
                              className="inline-flex items-center gap-0.5 rounded-md bg-emerald-500/15 px-2 py-0.5 text-[10px] font-bold text-emerald-400 hover:bg-emerald-500 hover:text-white cursor-pointer"
                            >
                              <Check className="h-3 w-3" />
                              تسویه
                            </button>
                          ) : (
                            <span className="text-[10px] font-bold text-emerald-400">تسویه‌شده</span>
                          )}
                          <button
                            type="button"
                            title="حذف فاز"
                            onClick={async () => {
                              if (!confirm(`فاز «${m.title}» حذف شود؟`)) return;
                              await api.deleteMilestone(m.id);
                              pushToast('فاز حذف شد', m.title, 'info');
                              await refreshAll();
                            }}
                            className="p-0.5 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                          >
                            <Trash2 className="h-3 w-3" />
                          </button>
                        </div>
                      </div>
                    ))}
                  {msAddFor === p.id && (
                    <form
                      onSubmit={async (e) => {
                        e.preventDefault();
                        const num = Number(toLatinDigits(msAmt).replace(/,/g, '')) || 0;
                        if (!msTitle.trim() || num <= 0) return;
                        await api.createMilestone({
                          project_id: p.id,
                          title: msTitle.trim(),
                          amount: num,
                          currency: p.currency,
                        });
                        setMsAddFor(null);
                        pushToast('فاز جدید اضافه شد', msTitle.trim(), 'success');
                        await refreshAll();
                      }}
                      className="flex items-center gap-1.5 pt-1"
                    >
                      <input
                        required
                        value={msTitle}
                        onChange={(e) => setMsTitle(e.target.value)}
                        placeholder="عنوان فاز..."
                        className="input-field !py-1 !text-[11px] flex-1"
                      />
                      <input
                        required
                        value={msAmt}
                        onChange={(e) => setMsAmt(e.target.value)}
                        placeholder={`مبلغ (${p.currency})`}
                        className="input-field !py-1 !text-[11px] w-28 tnum"
                        dir="ltr"
                      />
                      <button type="submit" className="rounded-lg bg-indigo-500 px-2.5 py-1 text-[11px] font-bold text-white cursor-pointer">
                        ثبت
                      </button>
                    </form>
                  )}
                </div>

                <div className="flex flex-wrap items-center justify-between gap-2 border-t border-[var(--border-subtle)] pt-3 text-[11px] text-[var(--text-muted)]">
                  <div className="flex flex-wrap items-center gap-2">
                    {activeTimer?.projectId === p.id ? (
                      <button
                        onClick={stopProjectTimer}
                        className="flex items-center gap-1 rounded-lg bg-emerald-500 px-2.5 py-1 text-[11px] font-bold text-white hover:bg-emerald-400 cursor-pointer"
                      >
                        <Square className="h-3 w-3 fill-current" />
                        توقف و ثبت زمان
                      </button>
                    ) : (
                      <button
                        onClick={() => startProjectTimer(p)}
                        className="flex items-center gap-1 rounded-lg bg-indigo-500/15 px-2.5 py-1 text-[11px] font-semibold text-indigo-400 hover:bg-indigo-500/25 cursor-pointer"
                      >
                        <Play className="h-3 w-3 fill-current" />
                        شروع تایمر کار
                      </button>
                    )}
                    <span className="tnum inline-flex items-center gap-1 rounded-md bg-[var(--bg-surface-2)] px-2 py-1 text-[10px]">
                      <Clock className="h-3 w-3 text-indigo-400" />
                      {fmtDigits(p.logged_hours, settings.persian_digits)} ساعت ثبت‌شده
                    </span>
                    {p.tags.slice(0, 2).map((tg) => (
                      <span key={tg} className="rounded-md bg-[var(--bg-surface-2)] px-2 py-0.5">
                        #{tg}
                      </span>
                    ))}
                  </div>
                  <span className="tnum">
                    تحویل: {p.jalali_due_date ? fmtDigits(p.jalali_due_date, settings.persian_digits) : 'تعیین نشده'}
                  </span>
                </div>
              </div>
            );
          })}
        </div>
      )}

      {/* INVOICES TAB */}
      {tab === 'invoices' && (
        <div className="surface-card overflow-hidden">
          <div className="overflow-x-auto">
            <table className="w-full text-right text-xs">
              <thead className="border-b border-[var(--border-subtle)] bg-[var(--bg-surface-2)]/70 text-[var(--text-secondary)]">
                <tr>
                  <th className="px-4 py-3 font-semibold">شماره فاکتور</th>
                  <th className="px-4 py-3 font-semibold">عنوان و کارفرما</th>
                  <th className="px-4 py-3 font-semibold">سررسید شمسی</th>
                  <th className="px-4 py-3 font-semibold">مبلغ کل</th>
                  <th className="px-4 py-3 font-semibold">مانده</th>
                  <th className="px-4 py-3 font-semibold">وضعیت</th>
                  <th className="px-4 py-3 font-semibold">عملیات</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {invoices.map((inv) => {
                  const st = INVOICE_STATUS_META[inv.status] ?? INVOICE_STATUS_META.sent;
                  return (
                    <tr key={inv.id} className="hover:bg-[var(--bg-surface-2)]/30 transition">
                      <td className="px-4 py-3.5 font-mono font-bold text-indigo-400" dir="ltr">
                        {inv.invoice_number}
                      </td>
                      <td className="px-4 py-3.5">
                        <div className="font-bold">{inv.title}</div>
                        <div className="text-[11px] text-[var(--text-muted)]">{inv.client_name}</div>
                      </td>
                      <td className="tnum px-4 py-3.5 text-[var(--text-secondary)]">
                        {fmtDigits(inv.jalali_due_date, settings.persian_digits)}
                      </td>
                      <td className="tnum px-4 py-3.5 font-bold">{fmtMoney(inv.total, inv.currency, settings)}</td>
                      <td className="tnum px-4 py-3.5 font-bold text-amber-400">
                        {inv.remaining_amount > 0 ? fmtMoney(inv.remaining_amount, inv.currency, settings) : '—'}
                      </td>
                      <td className="px-4 py-3.5">
                        <span className={`rounded-full px-2.5 py-1 text-[11px] font-semibold ${st.badge}`}>
                          {st.label}
                        </span>
                      </td>
                      <td className="px-4 py-3.5">
                        <div className="flex items-center gap-1.5">
                          <button
                            onClick={() => setPreviewInvoice(inv)}
                            className="btn-ghost !px-2.5 !py-1.5 !text-[11px]"
                          >
                            <Eye className="h-3.5 w-3.5" />
                            مشاهده / PDF
                          </button>
                          {inv.remaining_amount > 0 && (
                            <button
                              onClick={() => {
                                setPayingInvoice(inv);
                                setPayAmount(String(inv.remaining_amount));
                              }}
                              className="flex items-center gap-1 rounded-lg bg-emerald-500/15 px-2.5 py-1.5 text-[11px] font-bold text-emerald-400 hover:bg-emerald-500/25 cursor-pointer"
                            >
                              <CheckCircle2 className="h-3.5 w-3.5" />
                              تسویه
                            </button>
                          )}
                          {inv.paid_amount <= 0 && (
                            <button
                              type="button"
                              title="حذف صورتحساب پرداخت‌نشده"
                              onClick={async () => {
                                if (!confirm(`صورتحساب ${inv.invoice_number} حذف شود؟`)) return;
                                try {
                                  await api.deleteInvoice(inv.id);
                                  pushToast('صورتحساب حذف شد', inv.invoice_number, 'info');
                                  await refreshAll();
                                } catch (err) {
                                  pushToast('خطا', err instanceof Error ? err.message : 'حذف ناموفق بود', 'error');
                                }
                              }}
                              className="p-1.5 text-[var(--text-muted)] hover:text-rose-400 cursor-pointer"
                            >
                              <Trash2 className="h-3.5 w-3.5" />
                            </button>
                          )}
                        </div>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </div>
      )}

      {/* CLIENTS TAB */}
      {tab === 'clients' && (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {clients.map((c) => (
            <div key={c.id} className="surface-card surface-card-hover p-5 space-y-4">
              <div className="flex items-start justify-between">
                <div>
                  <h3 className="text-sm font-bold">{c.name}</h3>
                  {c.company && <div className="text-xs text-indigo-400 mt-0.5">{c.company}</div>}
                </div>
                <span className="tnum rounded-lg bg-[var(--bg-surface-2)] px-2.5 py-1 text-[11px] font-semibold text-[var(--text-secondary)]">
                  {fmtDigits(c.projects_count, settings.persian_digits)} پروژه
                </span>
              </div>

              <div className="space-y-1.5 text-[11px] text-[var(--text-secondary)]">
                {c.phone && (
                  <div className="flex items-center gap-2">
                    <Phone className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                    <span className="tnum" dir="ltr">{c.phone}</span>
                  </div>
                )}
                {c.email && (
                  <div className="flex items-center gap-2">
                    <Mail className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                    <span dir="ltr">{c.email}</span>
                  </div>
                )}
                {c.telegram && (
                  <div className="flex items-center gap-2">
                    <Send className="h-3.5 w-3.5 text-[var(--text-muted)]" />
                    <span dir="ltr">{c.telegram}</span>
                  </div>
                )}
              </div>

              <div className="grid grid-cols-2 gap-2 border-t border-[var(--border-subtle)] pt-3 text-xs">
                <div>
                  <div className="text-[10px] text-[var(--text-muted)]">کل دریافتی</div>
                  <div className="tnum font-bold text-emerald-400">{fmtMoney(c.total_paid_irt, 'IRT', settings)}</div>
                </div>
                <div>
                  <div className="text-[10px] text-[var(--text-muted)]">مانده طلب</div>
                  <div className="tnum font-bold text-amber-400">{fmtMoney(c.outstanding_irt, 'IRT', settings)}</div>
                </div>
              </div>
            </div>
          ))}
        </div>
      )}

      {/* Printable Invoice Preview */}
      <InvoicePreviewModal
        invoice={previewInvoice}
        settings={settings}
        onClose={() => setPreviewInvoice(null)}
        onPayClick={(inv) => {
          setPayingInvoice(inv);
          setPayAmount(String(inv.remaining_amount));
        }}
      />

      {/* Pay Invoice Modal */}
      {payingInvoice && (
        <div className="fixed inset-0 z-[55] flex items-center justify-center bg-black/65 p-4 backdrop-blur-sm" onClick={() => setPayingInvoice(null)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between">
              <h3 className="text-sm font-bold">ثبت پرداخت فاکتور {payingInvoice.invoice_number}</h3>
              <button onClick={() => setPayingInvoice(null)} className="cursor-pointer text-[var(--text-muted)]"><X className="h-4 w-4" /></button>
            </div>
            <form onSubmit={handlePayInvoice} className="space-y-3">
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">واریز به حساب</label>
                <select value={payAccountId} onChange={(e) => setPayAccountId(e.target.value)} className="input-field">
                  {accounts.map((a) => (
                    <option key={a.id} value={a.id}>{a.name} ({a.currency})</option>
                  ))}
                </select>
              </div>
              <div>
                <label className="mb-1 block text-xs text-[var(--text-secondary)]">مبلغ دریافتی ({payingInvoice.currency})</label>
                <input value={payAmount} onChange={(e) => setPayAmount(e.target.value)} className="input-field tnum font-bold" dir="ltr" />
              </div>
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setPayingInvoice(null)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">تایید و ثبت درآمد</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Add Client Modal */}
      {clientModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setClientModal(false)}>
          <div className="surface-card animate-in w-full max-w-md p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">افزودن کارفرمای جدید</h3><button onClick={() => setClientModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={handleCreateClient} className="space-y-3">
              <input required value={cName} onChange={(e) => setCName(e.target.value)} placeholder="نام کارفرما *" className="input-field" />
              <input value={cCompany} onChange={(e) => setCCompany(e.target.value)} placeholder="نام شرکت / استودیو" className="input-field" />
              <input value={cPhone} onChange={(e) => setCPhone(e.target.value)} placeholder="شماره تماس" className="input-field" dir="ltr" />
              <input value={cEmail} onChange={(e) => setCEmail(e.target.value)} placeholder="ایمیل" className="input-field" dir="ltr" />
              <input value={cTelegram} onChange={(e) => setCTelegram(e.target.value)} placeholder="آیدی تلگرام (@username)" className="input-field" dir="ltr" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setClientModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ثبت کارفرما</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Add Project Modal */}
      {projectModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setProjectModal(false)}>
          <div className="surface-card animate-in w-full max-w-lg p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">ایجاد پروژه فریلنسری جدید</h3><button onClick={() => setProjectModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={handleCreateProject} className="space-y-3">
              <select value={pClientId} onChange={(e) => setPClientId(e.target.value)} className="input-field">
                {clients.map((c) => <option key={c.id} value={c.id}>{c.name} {c.company ? `(${c.company})` : ''}</option>)}
              </select>
              <input required value={pTitle} onChange={(e) => setPTitle(e.target.value)} placeholder="عنوان پروژه *" className="input-field" />
              <div className="grid grid-cols-2 gap-3">
                <input required value={pAmount} onChange={(e) => setPAmount(e.target.value)} placeholder="مبلغ قرارداد *" className="input-field tnum" dir="ltr" />
                <select value={pCurrency} onChange={(e) => setPCurrency(e.target.value)} className="input-field">
                  <option value="IRT">تومان (IRT)</option>
                  <option value="USDT">تتر (USDT)</option>
                  <option value="USD">دلار (USD)</option>
                  <option value="EUR">یورو (EUR)</option>
                </select>
              </div>
              <JalaliDatePicker value={pDue} onChange={setPDue} persianDigits={settings.persian_digits} placeholder="تاریخ تحویل شمسی (اختیاری)" />
              <textarea value={pDesc} onChange={(e) => setPDesc(e.target.value)} placeholder="توضیحات پروژه..." rows={2} className="input-field" />
              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setProjectModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">ایجاد پروژه</button>
              </div>
            </form>
          </div>
        </div>
      )}

      {/* Create Invoice Modal */}
      {invoiceModal && (
        <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-4 backdrop-blur-sm" onClick={() => setInvoiceModal(false)}>
          <div className="surface-card animate-in max-h-[88vh] w-full max-w-2xl overflow-y-auto p-5 space-y-4" onClick={(e) => e.stopPropagation()}>
            <div className="flex items-center justify-between"><h3 className="text-sm font-bold">صدور صورتحساب / فاکتور جدید</h3><button onClick={() => setInvoiceModal(false)} className="cursor-pointer"><X className="h-4 w-4" /></button></div>
            <form onSubmit={handleCreateInvoice} className="space-y-3">
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <select value={iClientId} onChange={(e) => setIClientId(e.target.value)} className="input-field">
                  {clients.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
                </select>
                <select value={iProjectId} onChange={(e) => setIProjectId(e.target.value)} className="input-field">
                  <option value="">پروژه مرتبط (اختیاری)</option>
                  {projects.map((p) => <option key={p.id} value={p.id}>{p.title}</option>)}
                </select>
              </div>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                <input required value={iTitle} onChange={(e) => setITitle(e.target.value)} placeholder="عنوان صورتحساب *" className="input-field sm:col-span-2" />
                <select value={iCurrency} onChange={(e) => setICurrency(e.target.value)} className="input-field">
                  <option value="IRT">تومان</option>
                  <option value="USDT">تتر</option>
                  <option value="USD">دلار</option>
                </select>
              </div>

              <div className="space-y-2">
                <div className="flex items-center justify-between text-xs font-semibold">
                  <span>ردیف‌های خدمات</span>
                  <button
                    type="button"
                    onClick={() => setIItems([...iItems, { description: '', quantity: '1', unit_price: '' }])}
                    className="text-indigo-400 hover:underline cursor-pointer"
                  >
                    + افزودن ردیف
                  </button>
                </div>
                {iItems.map((it, idx) => (
                  <div key={idx} className="grid grid-cols-12 gap-2">
                    <input
                      required
                      value={it.description}
                      onChange={(e) => setIItems(iItems.map((x, i) => (i === idx ? { ...x, description: e.target.value } : x)))}
                      placeholder="شرح خدمت"
                      className="input-field col-span-6 !text-xs"
                    />
                    <input
                      value={it.quantity}
                      onChange={(e) => setIItems(iItems.map((x, i) => (i === idx ? { ...x, quantity: e.target.value } : x)))}
                      placeholder="تعداد"
                      className="input-field tnum col-span-2 !text-xs"
                      dir="ltr"
                    />
                    <input
                      required
                      value={it.unit_price}
                      onChange={(e) => setIItems(iItems.map((x, i) => (i === idx ? { ...x, unit_price: e.target.value } : x)))}
                      placeholder="قیمت واحد"
                      className="input-field tnum col-span-4 !text-xs"
                      dir="ltr"
                    />
                  </div>
                ))}
              </div>

              <div className="grid grid-cols-2 gap-3">
                <div>
                  <label className="mb-1 block text-xs text-[var(--text-secondary)]">تخفیف (اختیاری)</label>
                  <input value={iDiscount} onChange={(e) => setIDiscount(e.target.value)} className="input-field tnum" dir="ltr" />
                </div>
              </div>

              <div className="flex justify-end gap-2 pt-2">
                <button type="button" onClick={() => setInvoiceModal(false)} className="btn-ghost">انصراف</button>
                <button type="submit" className="btn-primary">صدور صورتحساب</button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
};
