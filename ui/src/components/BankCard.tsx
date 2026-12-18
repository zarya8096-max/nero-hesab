import React, { useState } from 'react';
import { Check, Coins, Copy, CreditCard, Landmark, PiggyBank, Wallet } from 'lucide-react';
import { cardGradientStyle, fmtCardNumber, fmtMoney } from '../lib/format';
import type { Account, AppSettings } from '../lib/types';

interface BankCardProps {
  account: Account;
  settings: AppSettings;
  compact?: boolean;
  onClick?: () => void;
}

export const BankCard: React.FC<BankCardProps> = ({ account, settings, compact = false, onClick }) => {
  const [copied, setCopied] = useState(false);

  const copyCard = (e: React.MouseEvent) => {
    e.stopPropagation();
    const val = account.card_number || account.sheba || account.name;
    navigator.clipboard?.writeText(val);
    setCopied(true);
    setTimeout(() => setCopied(false), 1800);
  };

  const Icon =
    account.account_type === 'crypto' || account.account_type === 'fx'
      ? Coins
      : account.account_type === 'cash'
        ? Wallet
        : account.account_type === 'savings'
          ? PiggyBank
          : account.icon === 'landmark'
            ? Landmark
            : CreditCard;

  return (
    <div
      onClick={onClick}
      style={{
        background: cardGradientStyle(account.color),
        border: '1px solid rgba(255,255,255,0.12)',
      }}
      className={`relative overflow-hidden rounded-2xl text-white select-none transition-transform duration-150 hover:-translate-y-0.5 ${
        onClick ? 'cursor-pointer' : ''
      } ${compact ? 'p-4 min-w-[250px]' : 'p-5 min-h-[184px] flex flex-col justify-between'}`}
    >
      {/* Subtle engraved hairline geometric grid + satin EMV chip accent (no AI blur orbs) */}
      <div
        className="pointer-events-none absolute inset-0 opacity-[0.07]"
        style={{
          backgroundImage:
            'repeating-linear-gradient(-30deg, rgba(255,255,255,0.6) 0, rgba(255,255,255,0.6) 1px, transparent 1px, transparent 18px)',
        }}
      />
      {!compact && (
        <div
          className="pointer-events-none absolute top-14 left-5 h-6 w-8 rounded-md border border-amber-200/35 opacity-55"
          style={{
            background: 'linear-gradient(135deg, rgba(245, 208, 120, 0.35), rgba(180, 130, 50, 0.15))',
          }}
        />
      )}

      {/* Top row */}
      <div className="relative z-10 flex items-start justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-white/15 backdrop-blur-md">
            <Icon className="h-4.5 w-4.5 text-white" />
          </div>
          <div>
            <div className="text-sm font-bold leading-tight">{account.name}</div>
            <div className="text-[11px] text-white/75 mt-0.5">
              {account.bank_name || (account.currency === 'IRT' ? 'حساب تومانی' : `حساب ${account.currency}`)}
            </div>
          </div>
        </div>
        <div className="flex items-center gap-1.5">
          {account.is_default && (
            <span className="rounded-full bg-white/20 px-2 py-0.5 text-[10px] font-medium backdrop-blur-sm">
              پیش‌فرض
            </span>
          )}
          <span className="rounded-lg bg-black/20 px-2 py-0.5 text-[11px] font-semibold tracking-wider">
            {account.currency}
          </span>
        </div>
      </div>

      {/* Balance */}
      <div className={`relative z-10 ${compact ? 'mt-4' : 'mt-6'}`}>
        <div className="text-[11px] text-white/70">موجودی فعلی</div>
        <div className={`tnum font-extrabold tracking-tight mt-0.5 ${compact ? 'text-lg' : 'text-2xl'}`}>
          {fmtMoney(account.balance, account.currency, settings)}
        </div>
        {account.currency !== 'IRT' && (
          <div className="tnum text-xs text-white/80 mt-0.5">
            ≈ {fmtMoney(account.balance_irt, 'IRT', settings)}
          </div>
        )}
      </div>

      {/* Card Number / Footer */}
      {!compact && (
        <div className="relative z-10 mt-5 flex items-center justify-between gap-2 border-t border-white/15 pt-3">
          <div className="tnum text-xs font-medium tracking-widest text-white/90" dir="ltr">
            {account.card_number ? fmtCardNumber(account.card_number, settings.persian_digits) : account.sheba || 'بدون شماره کارت'}
          </div>
          {(account.card_number || account.sheba) && (
            <button
              onClick={copyCard}
              title="کپی شماره کارت"
              className="flex items-center gap-1 rounded-lg bg-white/15 px-2 py-1 text-[11px] font-medium text-white hover:bg-white/25 transition cursor-pointer"
            >
              {copied ? <Check className="h-3.5 w-3.5" /> : <Copy className="h-3.5 w-3.5" />}
              {copied ? 'کپی شد' : 'کپی'}
            </button>
          )}
        </div>
      )}
    </div>
  );
};
