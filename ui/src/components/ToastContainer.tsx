import React from 'react';
import { Bot, CheckCircle2, Info, XCircle } from 'lucide-react';
import { useApp } from '../lib/AppContext';

export const ToastContainer: React.FC = () => {
  const { toasts } = useApp();
  if (toasts.length === 0) return null;

  return (
    <div className="no-print fixed bottom-5 left-5 z-[60] flex flex-col gap-2.5 max-w-sm">
      {toasts.map((t) => {
        const Icon =
          t.tone === 'agent'
            ? Bot
            : t.tone === 'success'
              ? CheckCircle2
              : t.tone === 'error'
                ? XCircle
                : Info;
        const borderClass =
          t.tone === 'agent'
            ? 'border-indigo-500/50 bg-[var(--bg-surface)]'
            : t.tone === 'success'
              ? 'border-emerald-500/40 bg-[var(--bg-surface)]'
              : t.tone === 'error'
                ? 'border-rose-500/40 bg-[var(--bg-surface)]'
                : 'border-[var(--border-strong)] bg-[var(--bg-surface)]';
        const iconColor =
          t.tone === 'agent'
            ? 'text-indigo-400'
            : t.tone === 'success'
              ? 'text-emerald-400'
              : t.tone === 'error'
                ? 'text-rose-400'
                : 'text-sky-400';

        return (
          <div
            key={t.id}
            className={`animate-in flex items-start gap-3 rounded-2xl border px-4 py-3 shadow-2xl ${borderClass}`}
          >
            <Icon className={`mt-0.5 h-4.5 w-4.5 shrink-0 ${iconColor}`} />
            <div className="min-w-0">
              <div className="text-xs font-bold text-[var(--text-primary)]">{t.title}</div>
              {t.subtitle && <div className="mt-0.5 text-[11px] text-[var(--text-secondary)]">{t.subtitle}</div>}
            </div>
          </div>
        );
      })}
    </div>
  );
};
