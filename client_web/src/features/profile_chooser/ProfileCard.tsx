import React, { useState } from 'react';
import { Check, ChevronDown, Sparkles } from 'lucide-react';
import { FeatureRow, ProfileId } from './types';

interface ProfileCardProps {
  readonly id: ProfileId;
  readonly selected: boolean;
  readonly recommended: boolean;
  readonly features: readonly FeatureRow[];
  readonly onSelect: (id: ProfileId) => void;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export const ProfileCard: React.FC<ProfileCardProps> = ({ id, selected, recommended, features, onSelect, t }) => {
  const [open, setOpen] = useState(false);
  const listId = `profile-features-${id}`;
  return (
    <div
      className={`relative rounded-2xl border p-4 transition ${
        selected ? 'border-sky-400/70 bg-sky-400/10 shadow-lg shadow-sky-500/10' : 'border-white/10 bg-white/5 hover:border-white/25'
      }`}
    >
      <button
        type="button"
        role="radio"
        aria-checked={selected}
        onClick={() => onSelect(id)}
        className="flex w-full items-start gap-3 text-left focus:outline-none focus-visible:ring-2 focus-visible:ring-sky-300 rounded-xl"
      >
        <span
          className={`mt-0.5 flex h-5 w-5 shrink-0 items-center justify-center rounded-full border ${
            selected ? 'border-sky-300 bg-sky-400 text-slate-950' : 'border-white/30'
          }`}
        >
          {selected && <Check className="h-3.5 w-3.5" aria-hidden="true" />}
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex flex-wrap items-center gap-2">
            <span className="text-base font-semibold text-white">{t(`profile_${id}_title`)}</span>
            {recommended && (
              <span className="inline-flex items-center gap-1 rounded-full bg-violet-500/20 px-2 py-0.5 text-[11px] font-semibold uppercase tracking-wide text-violet-200">
                <Sparkles className="h-3 w-3" aria-hidden="true" />
                {t('recommended')}
              </span>
            )}
          </span>
          <span className="mt-1 block text-sm leading-relaxed text-slate-300">{t(`profile_${id}_body`)}</span>
        </span>
      </button>
      <button
        type="button"
        aria-expanded={open}
        aria-controls={listId}
        onClick={() => setOpen((value) => !value)}
        className="mt-3 flex items-center gap-1 text-xs font-medium text-sky-300 hover:text-sky-200 focus:outline-none focus-visible:underline"
      >
        {t('details', { count: features.length })}
        <ChevronDown className={`h-3.5 w-3.5 transition ${open ? 'rotate-180' : ''}`} aria-hidden="true" />
      </button>
      {open && (
        <ul id={listId} className="mt-2 grid max-h-44 grid-cols-1 gap-1 overflow-y-auto pr-1 text-sm text-slate-200 cq-sm:grid-cols-2">
          {features.map((feature) => (
            <li key={feature.id} className="flex items-center gap-2 truncate">
              <span aria-hidden="true">{feature.icon}</span>
              <span className="truncate">{feature.name}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
};
