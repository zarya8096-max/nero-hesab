import React from 'react';
import { CheckCircle2, Printer, X } from 'lucide-react';
import { fmtDigits, fmtMoney, INVOICE_STATUS_META } from '../lib/format';
import type { AppSettings, Invoice } from '../lib/types';

interface Props {
  invoice: Invoice | null;
  settings: AppSettings;
  onClose: () => void;
  onPayClick?: (inv: Invoice) => void;
}

export const InvoicePreviewModal: React.FC<Props> = ({ invoice, settings, onClose, onPayClick }) => {
  if (!invoice) return null;
  const meta = INVOICE_STATUS_META[invoice.status] ?? INVOICE_STATUS_META.sent;

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-4 backdrop-blur-sm"
      onClick={onClose}
    >
      <div
        className="surface-card print-only-area animate-in max-h-[90vh] w-full max-w-3xl overflow-y-auto"
        onClick={(e) => e.stopPropagation()}
      >
        {/* Top Action Bar (hidden when printing) */}
        <div className="no-print flex items-center justify-between border-b border-[var(--border-subtle)] px-6 py-4">
          <div className="flex items-center gap-2.5">
            <span className="font-mono text-sm font-bold text-indigo-400" dir="ltr">
              {invoice.invoice_number}
            </span>
            <span className={`rounded-full px-2.5 py-0.5 text-xs font-semibold ${meta.badge}`}>{meta.label}</span>
          </div>
          <div className="flex items-center gap-2">
            {invoice.remaining_amount > 0 && onPayClick && (
              <button onClick={() => onPayClick(invoice)} className="btn-primary !py-2 !text-xs">
                <CheckCircle2 className="h-4 w-4" />
                ثبت پرداخت / واریز
              </button>
            )}
            <button onClick={() => window.print()} className="btn-ghost !py-2 !text-xs">
              <Printer className="h-4 w-4" />
              چاپ / ذخیره PDF
            </button>
            <button
              onClick={onClose}
              className="flex h-8 w-8 items-center justify-center rounded-lg text-[var(--text-muted)] hover:bg-[var(--bg-surface-2)] cursor-pointer"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>

        {/* Printable Invoice Body */}
        <div className="p-8 space-y-6">
          <div className="flex flex-wrap items-start justify-between gap-6 border-b border-[var(--border-subtle)] pb-6">
            <div>
              <div className="text-xl font-black tracking-tight">{settings.freelancer_name}</div>
              <div className="text-xs text-[var(--text-secondary)] mt-1">{settings.freelancer_title}</div>
              <div className="tnum mt-2 text-xs text-[var(--text-muted)]">
                {settings.freelancer_phone} • {settings.freelancer_email}
              </div>
            </div>
            <div className="text-left">
              <div className="text-2xl font-black text-indigo-400">صورتحساب خدمات</div>
              <div className="mt-1 font-mono text-sm font-bold" dir="ltr">
                {invoice.invoice_number}
              </div>
              <div className="tnum mt-2 space-y-0.5 text-xs text-[var(--text-secondary)]">
                <div>تاریخ صدور: {fmtDigits(invoice.jalali_issue_date, settings.persian_digits)}</div>
                <div>سررسید پرداخت: {fmtDigits(invoice.jalali_due_date, settings.persian_digits)}</div>
              </div>
            </div>
          </div>

          <div className="grid grid-cols-1 gap-4 rounded-2xl bg-[var(--bg-surface-2)] p-4 sm:grid-cols-2">
            <div>
              <div className="text-[11px] text-[var(--text-muted)]">صادر شده برای کارفرما</div>
              <div className="mt-1 text-base font-bold">{invoice.client_name}</div>
              {invoice.project_title && (
                <div className="mt-0.5 text-xs text-[var(--text-secondary)]">پروژه: {invoice.project_title}</div>
              )}
            </div>
            <div>
              <div className="text-[11px] text-[var(--text-muted)]">عنوان صورتحساب</div>
              <div className="mt-1 text-sm font-semibold">{invoice.title}</div>
            </div>
          </div>

          {/* Line Items Table */}
          <div className="overflow-hidden rounded-2xl border border-[var(--border-subtle)]">
            <table className="w-full text-right text-xs">
              <thead className="bg-[var(--bg-surface-2)] text-[var(--text-secondary)]">
                <tr>
                  <th className="px-4 py-3 font-semibold">#</th>
                  <th className="px-4 py-3 font-semibold">شرح خدمات</th>
                  <th className="px-4 py-3 font-semibold">تعداد / ساعت</th>
                  <th className="px-4 py-3 font-semibold">مبلغ واحد</th>
                  <th className="px-4 py-3 font-semibold">جمع ردیف</th>
                </tr>
              </thead>
              <tbody className="divide-y divide-[var(--border-subtle)]">
                {invoice.items.map((item, idx) => (
                  <tr key={idx}>
                    <td className="tnum px-4 py-3 text-[var(--text-muted)]">
                      {fmtDigits(idx + 1, settings.persian_digits)}
                    </td>
                    <td className="px-4 py-3 font-medium">{item.description}</td>
                    <td className="tnum px-4 py-3">{fmtDigits(item.quantity, settings.persian_digits)}</td>
                    <td className="tnum px-4 py-3">{fmtMoney(item.unit_price, invoice.currency, settings)}</td>
                    <td className="tnum px-4 py-3 font-bold">{fmtMoney(item.total, invoice.currency, settings)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>

          {/* Totals */}
          <div className="flex flex-col items-end">
            <div className="w-full max-w-xs space-y-2 rounded-2xl bg-[var(--bg-surface-2)] p-4 text-xs">
              <div className="flex justify-between">
                <span className="text-[var(--text-secondary)]">جمع جزء:</span>
                <span className="tnum font-semibold">{fmtMoney(invoice.subtotal, invoice.currency, settings)}</span>
              </div>
              {invoice.discount > 0 && (
                <div className="flex justify-between text-emerald-400">
                  <span>تخفیف:</span>
                  <span className="tnum font-semibold">-{fmtMoney(invoice.discount, invoice.currency, settings)}</span>
                </div>
              )}
              {invoice.tax_amount > 0 && (
                <div className="flex justify-between">
                  <span className="text-[var(--text-secondary)]">
                    مالیات ({fmtDigits(invoice.tax_percent, settings.persian_digits)}٪):
                  </span>
                  <span className="tnum font-semibold">{fmtMoney(invoice.tax_amount, invoice.currency, settings)}</span>
                </div>
              )}
              <div className="flex justify-between border-t border-[var(--border-subtle)] pt-2 text-sm font-extrabold">
                <span>مبلغ قابل پرداخت:</span>
                <span className="tnum text-indigo-400">{fmtMoney(invoice.total, invoice.currency, settings)}</span>
              </div>
              {invoice.paid_amount > 0 && (
                <>
                  <div className="flex justify-between text-emerald-400">
                    <span>پرداخت شده:</span>
                    <span className="tnum font-semibold">{fmtMoney(invoice.paid_amount, invoice.currency, settings)}</span>
                  </div>
                  <div className="flex justify-between font-bold text-amber-400">
                    <span>مانده:</span>
                    <span className="tnum">{fmtMoney(invoice.remaining_amount, invoice.currency, settings)}</span>
                  </div>
                </>
              )}
            </div>
          </div>

          {/* Payment Info & Notes */}
          {(invoice.payment_info || invoice.notes) && (
            <div className="space-y-2 rounded-2xl border border-indigo-500/20 bg-indigo-500/[0.05] p-4 text-xs">
              {invoice.payment_info && (
                <div>
                  <span className="font-bold text-indigo-400">اطلاعات واریز: </span>
                  <span className="tnum text-[var(--text-primary)]">{invoice.payment_info}</span>
                </div>
              )}
              {invoice.notes && (
                <div className="text-[var(--text-secondary)]">
                  <span className="font-semibold">توضیحات: </span>
                  {invoice.notes}
                </div>
              )}
            </div>
          )}

          <div className="text-center text-[11px] text-[var(--text-muted)]">
            صادر شده با نِرو فریلنس (Nero Freelance) — حسابداری مدرن و هوشمند فریلنسری
          </div>
        </div>
      </div>
    </div>
  );
};
