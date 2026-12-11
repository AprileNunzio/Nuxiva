import React from 'react';
import { ShieldCheck, ShieldOff } from 'lucide-react';
import { Pill, Stat, StatRow, Toggle } from '../../../shared/kit';
import { DnsStatus } from '../../types';
import { Translate } from '../shared';
import { compact, percent } from './format';

interface Props {
  readonly status: DnsStatus;
  readonly busy: boolean;
  readonly lang: string;
  readonly t: Translate;
  readonly onToggle: (run: boolean) => void;
}

const RADIUS = 52;
const CIRCUMFERENCE = 2 * Math.PI * RADIUS;

export const DnsHero: React.FC<Props> = ({ status, busy, lang, t, onToggle }) => {
  const stats = status.stats;
  const total = stats.total ?? 0;
  const blocked = stats.blocked ?? 0;
  const ratio = percent(blocked, total);
  const active = status.running && status.config.enabled;
  const offset = CIRCUMFERENCE * (1 - ratio / 100);
  const tone = active ? 'text-success' : 'text-on-surface-variant';

  return (
    <section
      aria-label={t('dns_title')}
      className={`md-enter relative overflow-hidden rounded-3xl p-5 sm:p-6 ${active ? 'bg-gradient-to-br from-success-container via-surface-container-low to-primary-container' : 'bg-surface-container-low'}`}
    >
      <div className="flex flex-wrap items-center gap-6">
        <div className="relative h-36 w-36 shrink-0" role="img" aria-label={t('dns_ratio', { n: ratio })}>
          <svg viewBox="0 0 120 120" className={`h-full w-full -rotate-90 ${tone}`} aria-hidden="true">
            <circle cx="60" cy="60" r={RADIUS} fill="none" stroke="currentColor" strokeOpacity="0.15" strokeWidth="10" />
            <circle
              cx="60"
              cy="60"
              r={RADIUS}
              fill="none"
              stroke="currentColor"
              strokeWidth="10"
              strokeLinecap="round"
              strokeDasharray={CIRCUMFERENCE}
              strokeDashoffset={offset}
              style={{ transition: 'stroke-dashoffset 900ms cubic-bezier(0.2, 0, 0, 1)' }}
            />
          </svg>
          <div className="absolute inset-0 flex flex-col items-center justify-center">
            {active ? <ShieldCheck className="h-6 w-6 text-success" aria-hidden="true" /> : <ShieldOff className="h-6 w-6 text-on-surface-variant" aria-hidden="true" />}
            <span className="text-3xl font-bold tabular-nums text-on-surface">{ratio}%</span>
            <span className="text-[10px] font-semibold uppercase tracking-wider text-on-surface-variant">{t('dns_blocked_label')}</span>
          </div>
        </div>
        <div className="min-w-0 flex-1">
          <h2 className="text-lg font-bold text-on-surface">{t(active ? 'dns_state_on' : 'dns_state_off')}</h2>
          <p className="mt-1 max-w-xl text-sm text-on-surface-variant">{t('dns_subtitle')}</p>
          <div className="mt-3 flex flex-wrap items-center gap-3">
            {status.installed ? (
              <label className="flex items-center gap-3 text-sm font-semibold text-on-surface">
                <Toggle checked={status.running} disabled={busy} label={t('dns_protect')} onChange={onToggle} />
                {t('dns_protect')}
              </label>
            ) : (
              <Pill tone="amber">{t('dns_not_installed')}</Pill>
            )}
            {status.running && status.address ? <Pill tone="cyan">{t('dns_address', { address: status.address })}</Pill> : null}
          </div>
        </div>
      </div>
      <div className="mt-5">
        <StatRow>
          <Stat label={t('dns_stat_total')} value={compact(total, lang)} />
          <Stat label={t('dns_stat_blocked')} value={compact(blocked, lang)} tone="rose" />
          <Stat label={t('dns_stat_cached')} value={compact(stats.cached ?? 0, lang)} tone="cyan" />
          <Stat label={t('dns_stat_listed')} value={compact(stats.listed_domains ?? 0, lang)} tone="emerald" />
        </StatRow>
      </div>
    </section>
  );
};
