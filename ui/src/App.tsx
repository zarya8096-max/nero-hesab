import React, { useState } from 'react';
import { AiSideDrawer } from './components/AiSideDrawer';
import { CommandPalette } from './components/CommandPalette';
import { QuickAddModal } from './components/QuickAddModal';
import { Sidebar } from './components/Sidebar';
import { ToastContainer } from './components/ToastContainer';
import { Topbar } from './components/Topbar';
import { AppProvider, useApp } from './lib/AppContext';
import { AccountsPage } from './pages/AccountsPage';
import { AgentHubPage } from './pages/AgentHubPage';
import { AiCopilotPage } from './pages/AiCopilotPage';
import { BudgetsGoalsPage } from './pages/BudgetsGoalsPage';
import { DashboardPage } from './pages/DashboardPage';
import { DebtsBillsPage } from './pages/DebtsBillsPage';
import { FreelancePage } from './pages/FreelancePage';
import { ReportsPage } from './pages/ReportsPage';
import { SettingsPage } from './pages/SettingsPage';
import { TransactionsPage } from './pages/TransactionsPage';

const MainShell: React.FC = () => {
  const { page, loading, serverOnline, refreshAll } = useApp();
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);

  const renderPage = () => {
    switch (page) {
      case 'dashboard':
        return <DashboardPage />;
      case 'transactions':
        return <TransactionsPage />;
      case 'accounts':
        return <AccountsPage />;
      case 'freelance':
        return <FreelancePage />;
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
        return <DashboardPage />;
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[var(--bg-canvas)] text-[var(--text-primary)]">
      <Sidebar collapsed={sidebarCollapsed} />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <Topbar onToggleSidebar={() => setSidebarCollapsed((v) => !v)} />

        {!serverOnline && !loading && (
          <div className="no-print flex items-center justify-between bg-rose-500/15 px-5 py-2 text-xs text-rose-300 border-b border-rose-500/25">
            <span>اتصال با سرور محلی نِرو حساب (پورت ۴۷۸۰) برقرار نشد.</span>
            <button onClick={refreshAll} className="underline font-bold cursor-pointer">
              تلاش مجدد
            </button>
          </div>
        )}

        <main className="flex-1 overflow-y-auto px-5 pt-5 md:px-7">
          <div className="mx-auto max-w-[1440px]">{renderPage()}</div>
        </main>
      </div>

      <QuickAddModal />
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
