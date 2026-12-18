import React, { Suspense, lazy, useState } from 'react';
import { AiSideDrawer } from './components/AiSideDrawer';
import { CommandPalette } from './components/CommandPalette';
import { ErrorBoundary } from './components/ErrorBoundary';
import { MobileBottomNav } from './components/MobileBottomNav';
import { QuickAddModal } from './components/QuickAddModal';
import { Sidebar } from './components/Sidebar';
import { SmsImportModal } from './components/SmsImportModal';
import { SplitExpenseModal } from './components/SplitExpenseModal';
import { ToastContainer } from './components/ToastContainer';
import { Topbar } from './components/Topbar';
import { TransactionEditDrawer } from './components/TransactionEditDrawer';
import { AppProvider, useApp } from './lib/AppContext';
import { APP_META, IS_BUSINESS_APP, IS_CORPORATE_APP, IS_FREELANCE_APP, IS_PERSONAL_APP } from './lib/edition';

// Compile-time dead-code-eliminated edition routes:
// Each standalone app bundles ONLY its own dashboard & specialized ERP modules!
const HomeDashboard: React.ComponentType = IS_PERSONAL_APP
  ? lazy(() => import('./components/PersonalDashboard').then((m) => ({ default: m.PersonalDashboard })))
  : IS_BUSINESS_APP
  ? lazy(() => import('./components/BusinessDashboard').then((m) => ({ default: m.BusinessDashboard })))
  : IS_CORPORATE_APP
  ? lazy(() => import('./components/CorporateDashboard').then((m) => ({ default: m.CorporateDashboard })))
  : lazy(() => import('./pages/DashboardPage').then((m) => ({ default: m.DashboardPage })));

const FreelancePage: React.ComponentType = IS_FREELANCE_APP
  ? lazy(() => import('./pages/FreelancePage').then((m) => ({ default: m.FreelancePage })))
  : () => null;

const PosPage: React.ComponentType = IS_BUSINESS_APP
  ? lazy(() => import('./pages/PosPage').then((m) => ({ default: m.PosPage })))
  : () => null;

const InventoryPage: React.ComponentType = IS_BUSINESS_APP
  ? lazy(() => import('./pages/InventoryPage').then((m) => ({ default: m.InventoryPage })))
  : () => null;

const BusinessInvoicesPartiesPage: React.ComponentType =
  IS_BUSINESS_APP || IS_CORPORATE_APP
    ? lazy(() =>
        import('./pages/BusinessInvoicesPartiesPage').then((m) => ({ default: m.BusinessInvoicesPartiesPage }))
      )
    : () => null;

const CorporatePayrollPage: React.ComponentType = IS_CORPORATE_APP
  ? lazy(() => import('./pages/CorporatePayrollPage').then((m) => ({ default: m.CorporatePayrollPage })))
  : () => null;

const CorporateAssetsPettyPage: React.ComponentType = IS_CORPORATE_APP
  ? lazy(() => import('./pages/CorporateAssetsPettyPage').then((m) => ({ default: m.CorporateAssetsPettyPage })))
  : () => null;

const CorporateGovernancePage: React.ComponentType = IS_CORPORATE_APP
  ? lazy(() => import('./pages/CorporateGovernancePage').then((m) => ({ default: m.CorporateGovernancePage })))
  : () => null;

const AccountingProPage = lazy(() =>
  import('./pages/AccountingProPage').then((m) => ({ default: m.AccountingProPage }))
);
const TransactionsPage = lazy(() =>
  import('./pages/TransactionsPage').then((m) => ({ default: m.TransactionsPage }))
);
const ImportStudioPage = lazy(() =>
  import('./pages/ImportStudioPage').then((m) => ({ default: m.ImportStudioPage }))
);
const AccountsPage = lazy(() => import('./pages/AccountsPage').then((m) => ({ default: m.AccountsPage })));
const BudgetsGoalsPage = lazy(() =>
  import('./pages/BudgetsGoalsPage').then((m) => ({ default: m.BudgetsGoalsPage }))
);
const DebtsBillsPage = lazy(() => import('./pages/DebtsBillsPage').then((m) => ({ default: m.DebtsBillsPage })));
const ReportsPage = lazy(() => import('./pages/ReportsPage').then((m) => ({ default: m.ReportsPage })));
const AiCopilotPage = lazy(() => import('./pages/AiCopilotPage').then((m) => ({ default: m.AiCopilotPage })));
const AgentHubPage = lazy(() => import('./pages/AgentHubPage').then((m) => ({ default: m.AgentHubPage })));
const SettingsPage = lazy(() => import('./pages/SettingsPage').then((m) => ({ default: m.SettingsPage })));

const PageLoader = () => (
  <div className="flex h-64 items-center justify-center text-xs text-[var(--text-muted)]">در حال بارگذاری...</div>
);

const MainShell: React.FC = () => {
  const { page, setPage, loading, serverOnline, refreshAll } = useApp();
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);

  const renderPage = () => {
    switch (page) {
      case 'dashboard':
        return <HomeDashboard />;
      case 'pos':
        return IS_BUSINESS_APP ? <PosPage /> : <HomeDashboard />;
      case 'inventory':
        return IS_BUSINESS_APP ? <InventoryPage /> : <HomeDashboard />;
      case 'parties':
        return IS_BUSINESS_APP || IS_CORPORATE_APP ? <BusinessInvoicesPartiesPage /> : <HomeDashboard />;
      case 'payroll':
        return IS_CORPORATE_APP ? <CorporatePayrollPage /> : <HomeDashboard />;
      case 'assets_petty':
        return IS_CORPORATE_APP ? <CorporateAssetsPettyPage /> : <HomeDashboard />;
      case 'governance':
        return IS_CORPORATE_APP ? <CorporateGovernancePage /> : <HomeDashboard />;
      case 'accounting':
        return <AccountingProPage />;
      case 'transactions':
        return <TransactionsPage />;
      case 'import':
        return <ImportStudioPage />;
      case 'accounts':
        return <AccountsPage />;
      case 'freelance':
        return IS_FREELANCE_APP ? <FreelancePage /> : <HomeDashboard />;
      case 'budgets':
        return <BudgetsGoalsPage />;
      case 'debts':
        return <DebtsBillsPage />;
      case 'reports':
        return <ReportsPage />;
      case 'copilot':
        return <AiCopilotPage />;
      case 'agents':
        return <AgentHubPage />;
      case 'settings':
        return <SettingsPage />;
      default:
        return <HomeDashboard />;
    }
  };

  return (
    <div className="flex h-[100dvh] w-screen overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Sidebar
        collapsed={sidebarCollapsed}
        mobileOpen={mobileMenuOpen}
        onCloseMobile={() => setMobileMenuOpen(false)}
      />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <Topbar
          onToggleSidebar={() => {
            if (window.innerWidth < 768) {
              setMobileMenuOpen((v) => !v);
            } else {
              setSidebarCollapsed((c) => !c);
            }
          }}
        />

        {!serverOnline && !loading && (
          <div className="no-print flex items-center justify-between bg-rose-500/15 px-4 py-2.5 text-xs text-rose-400 border-b border-rose-500/30">
            <span>
              ارتباط با سرور محلی {APP_META.nameFa} (پورت {APP_META.defaultPort}) برقرار نیست. لطفاً مطمئن شوید سرویس محلی در حال اجراست.
            </span>
            <button onClick={refreshAll} className="rounded-lg bg-rose-600 px-3 py-1 font-bold text-white cursor-pointer">
              تلاش مجدد
            </button>
          </div>
        )}

        <main className="flex-1 overflow-y-auto px-3.5 pt-4 pb-24 md:px-6 md:pt-5 md:pb-8">
          {loading ? (
            <div className="flex h-[70vh] flex-col items-center justify-center gap-3 text-sm text-[var(--text-muted)]">
              <div className="h-9 w-9 animate-pulse rounded-xl" style={{ background: 'var(--accent-primary)' }} />
              <span>در حال بارگذاری {APP_META.nameFa}...</span>
            </div>
          ) : (
            <ErrorBoundary onReset={() => setPage('dashboard')}>
              <Suspense fallback={<PageLoader />}>{renderPage()}</Suspense>
            </ErrorBoundary>
          )}
        </main>
      </div>

      <MobileBottomNav onOpenMenu={() => setMobileMenuOpen(true)} />

      {/* Global Overlays */}
      <QuickAddModal />
      <SmsImportModal />
      {IS_PERSONAL_APP && <SplitExpenseModal />}
      <TransactionEditDrawer />
      <CommandPalette />
      <AiSideDrawer />
      <ToastContainer />
    </div>
  );
};

export const App: React.FC = () => (
  <ErrorBoundary>
    <AppProvider>
      <MainShell />
    </AppProvider>
  </ErrorBoundary>
);

export default App;
