import React from 'react';
import { AlertTriangle, RefreshCw } from 'lucide-react';
import { APP_META } from '../lib/edition';

interface State {
  hasError: boolean;
  errorMessage: string;
}

export class ErrorBoundary extends React.Component<{ children: React.ReactNode; onReset?: () => void }, State> {
  state: State = { hasError: false, errorMessage: '' };

  static getDerivedStateFromError(error: Error): State {
    return { hasError: true, errorMessage: error?.message || 'خطای غیرمنتظره در رابط کاربری' };
  }

  componentDidCatch(error: Error, info: React.ErrorInfo) {
    console.error(`[${APP_META.nameEn}] UI Boundary caught error:`, error, info);
  }

  render() {
    if (this.state.hasError) {
      return (
        <div className="flex min-h-[60vh] flex-col items-center justify-center p-6 text-center">
          <div className="surface-card max-w-md space-y-4 p-6">
            <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-2xl bg-rose-500/15 text-rose-400">
              <AlertTriangle className="h-6 w-6" />
            </div>
            <h2 className="text-base font-black">خطای موقت در نمایش این بخش</h2>
            <p className="text-xs text-[var(--text-secondary)]">
              نگران نباشید — تمام اطلاعات مالی شما در دیتابیس محلی SQLite کاملاً محفوظ است.
            </p>
            <div className="rounded-xl bg-black/25 px-3 py-2 font-mono text-[11px] text-rose-300" dir="ltr">
              {this.state.errorMessage}
            </div>
            <div className="flex items-center justify-center gap-2 pt-2">
              <button
                onClick={() => {
                  this.setState({ hasError: false, errorMessage: '' });
                  this.props.onReset?.();
                }}
                className="btn-primary !text-xs"
              >
                <RefreshCw className="h-3.5 w-3.5" />
                تلاش مجدد و بازگشت
              </button>
              <button onClick={() => window.location.reload()} className="btn-ghost !text-xs">
                بارگذاری مجدد صفحه
              </button>
            </div>
          </div>
        </div>
      );
    }
    return this.props.children;
  }
}
