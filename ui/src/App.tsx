import React, { Suspense, lazy, useState } from 'react';
import { AiSideDrawer } from './components/AiSideDrawer';
import { CommandPalette } from './components/CommandPalette';
import { QuickAddModal } from './components/QuickAddModal';
import { Sidebar } from './components/Sidebar';
import { SmsImportModal } from './components/SmsImportModal';
import { SplitExpenseModal } from './components/SplitExpenseModal';
import { ToastContainer } from './components/ToastContainer';
import { Topbar } from './components/Topbar';
import { TransactionEditDrawer } from './components/TransactionEditDrawer';
import { AppProvider, useApp } from './lib/AppContext';
import { APP_META, IS_PERSONAL_APP } from './lib/edition';

// Compile-time dead-code-eliminated edition routes (Personal bundle excludes Freelance code & vice versa)
const HomeDashboard = IS_PERSONAL_APP
  ? lazy(() => import('./components/PersonalDashboard').then((m) => ({ default: m.PersonalDashboard })))
  : lazy(() => import('./pages/DashboardPage').then((m) => ({ default: m.DashboardPage })));
const TransactionsPage = lazy(() => import('./pages/TransactionsPage').then((m) => ({ default: m.TransactionsPage })));
const ImportStudioPage = lazy(() => import('./pages/ImportStudioPage').then((m) => ({ default: m.ImportStudioPage })));
const AccountsPage = lazy(() => import('./pages/AccountsPage').then((m) => ({ default: m.AccountsPage })));
const FreelancePage: React.ComponentType = IS_PERSONAL_APP
  ? () => null
  : lazy(() => import('./pages/FreelancePage').then((m) => ({ default: m.FreelancePage })));
const BudgetsGoalsPage = lazy(() => import('./pages/BudgetsGoalsPage').then((m) => ({ default: m.BudgetsGoalsPage })));
const DebtsBillsPage = lazy(() => import('./pages/DebtsBillsPage').then((m) => ({ default: m.DebtsBillsPage })));
const ReportsPage = lazy(() => import('./pages/ReportsPage').then((m) => ({ default: m.ReportsPage })));
const AiCopilotPage = lazy(() => import('./pages/AiCopilotPage').then((m) => ({ default: m.AiCopilotPage })));
const AgentHubPage = lazy(() => import('./pages/AgentHubPage').then((m) => ({ default: m.AgentHubPage })));
const SettingsPage = lazy(() => import('./pages/SettingsPage').then((m) => ({ default: m.SettingsPage })));

const PageLoader = () => (
  <div className="flex h-64 items-center justify-center text-xs text-[var(--text-muted)]">در حال بارگذاری...</div>
);

const MainShell: React.FC = () => {
  const { page, loading, serverOnline, refreshAll } = useApp();
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);

  const renderPage = () => {
    switch (page) {
      case 'dashboard':
        return <HomeDashboard />;
      case 'transactions':
        return <TransactionsPage />;
      case 'import':
        return <ImportStudioPage />;
      case 'accounts':
        return <AccountsPage />;
      case 'freelance':
        return IS_PERSONAL_APP ? <HomeDashboard /> : <FreelancePage />;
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
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Sidebar collapsed={sidebarCollapsed} />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <Topbar onToggleSidebar={() => setSidebarCollapsed((v) => !v)} />

        {!serverOnline && !loading && (
          <div className="no-print flex items-center justify-between bg-rose-500/15 px-5 py-2 text-xs text-rose-300 border-b border-rose-500/25">
            <span>
              اتصال با سرور محلی {APP_META.nameFa} (پورت {APP_META.defaultPort}) برقرار نشد.
            </span>
            <button onClick={refreshAll} className="underline font-bold cursor-pointer">
              تلاش مجدد
            </button>
          </div>
        )}

        <main className="flex-1 overflow-y-auto px-5 pt-5 md:px-7">
          <div className="mx-auto max-w-[1440px]">
            <Suspense fallback={<PageLoader />}>{renderPage()}</Suspense>
          </div>
        </main>
      </div>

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
  <AppProvider>
    <MainShell />
  </AppProvider>
);

export default App;
