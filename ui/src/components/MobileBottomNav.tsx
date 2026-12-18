import React from 'react';
import {
  ArrowLeftRight,
  Briefcase,
  Building2,
  Home,
  LayoutDashboard,
  Menu,
  Package,
  Plus,
  Scale,
  ShoppingCart,
  Store,
  Users,
} from 'lucide-react';
import { useApp } from '../lib/AppContext';
import { IS_BUSINESS_APP, IS_CORPORATE_APP, IS_PERSONAL_APP } from '../lib/edition';
import type { PageId } from '../lib/types';

export const MobileBottomNav: React.FC<{ onOpenMenu: () => void }> = ({ onOpenMenu }) => {
  const { page, setPage, openQuickAdd } = useApp();

  const items: { id: PageId | '__quick_add__' | '__menu__'; label: string; icon: React.FC<{ className?: string }>; primary?: boolean }[] = IS_PERSONAL_APP
    ? [
        { id: 'dashboard', label: 'خانه', icon: Home },
        { id: 'transactions', label: 'تراکنش‌ها', icon: ArrowLeftRight },
        { id: '__quick_add__', label: 'ثبت', icon: Plus, primary: true },
        { id: 'budgets', label: 'بودجه', icon: Scale },
        { id: '__menu__', label: 'منو', icon: Menu },
      ]
    : IS_BUSINESS_APP
    ? [
        { id: 'dashboard', label: 'داشبورد', icon: Store },
        { id: 'inventory', label: 'انبار', icon: Package },
        { id: 'pos', label: 'صندوق', icon: ShoppingCart, primary: true },
        { id: 'accounting', label: 'دفترکل', icon: Scale },
        { id: '__menu__', label: 'منو', icon: Menu },
      ]
    : IS_CORPORATE_APP
    ? [
        { id: 'dashboard', label: 'خزانه', icon: Building2 },
        { id: 'payroll', label: 'حقوق', icon: Users },
        { id: '__quick_add__', label: 'ثبت', icon: Plus, primary: true },
        { id: 'accounting', label: 'ترازکل', icon: Scale },
        { id: '__menu__', label: 'منو', icon: Menu },
      ]
    : [
        { id: 'dashboard', label: 'خانه', icon: LayoutDashboard },
        { id: 'freelance', label: 'پروژه‌ها', icon: Briefcase },
        { id: '__quick_add__', label: 'ثبت', icon: Plus, primary: true },
        { id: 'transactions', label: 'تراکنش‌ها', icon: ArrowLeftRight },
        { id: '__menu__', label: 'منو', icon: Menu },
      ];

  return (
    <nav
      style={{
        background: 'var(--bg-sidebar)',
        borderTop: '1px solid var(--border-subtle)',
      }}
      className="no-print md:hidden fixed bottom-0 inset-x-0 z-40 safe-bottom"
      aria-label="ناوبری موبایل"
    >
      <div className="grid grid-cols-5 items-center h-16 px-1.5">
        {items.map((item) => {
          const Icon = item.icon;
          const active = item.id !== '__menu__' && item.id !== '__quick_add__' && page === item.id;
          const handleClick = () => {
            if (item.id === '__menu__') {
              onOpenMenu();
            } else if (item.id === '__quick_add__') {
              openQuickAdd('expense');
            } else {
              setPage(item.id);
            }
          };

          if (item.primary) {
            return (
              <button
                key={item.id}
                onClick={handleClick}
                className="flex flex-col items-center justify-center gap-0.5 cursor-pointer"
              >
                <span
                  className="flex h-10 w-12 items-center justify-center rounded-xl text-white shadow-sm"
                  style={{ background: 'var(--accent-primary)' }}
                >
                  <Icon className="h-5 w-5" />
                </span>
                <span className="text-[10px] font-bold" style={{ color: 'var(--text-primary)' }}>
                  {item.label}
                </span>
              </button>
            );
          }

          return (
            <button
              key={item.id}
              onClick={handleClick}
              className="flex flex-col items-center justify-center gap-1 py-1.5 rounded-xl transition cursor-pointer"
              style={{
                color: active ? 'var(--accent-hover)' : 'var(--text-muted)',
              }}
            >
              <Icon className="h-5 w-5" />
              <span className={`text-[10px] ${active ? 'font-bold' : 'font-medium'}`}>{item.label}</span>
            </button>
          );
        })}
      </div>
    </nav>
  );
};
