import React, { FormEvent, useState } from 'react';
import { Activity, FlaskConical } from 'lucide-react';
import { Btn, Empty, List, Panel, Pill, Row, formatTime, inputClass } from '../../../shared/kit';
import { testDns } from '../../api';
import { DnsLookup, DnsStats } from '../../types';
import { Run, Translate } from '../shared';
import { ACTION_TONE, actionKind, compact, percent } from './format';

interface Props {
  readonly stats: Partial<DnsStats>;
  readonly busy: boolean;
  readonly lang: string;
  readonly t: Translate;
  readonly run: Run;
}

const BAR: Record<string, string> = {
  ads: 'bg-error',
  trackers: 'bg-warning',
  malware: 'bg-tertiary',
  phishing: 'bg-primary',
  custom: 'bg-success',
};

export const DnsActivity: React.FC<Props> = ({ stats, busy, lang, t, run }) => {
  const [name, setName] = useState('');
  const [result, setResult] = useState<DnsLookup | null>(null);
  const categories = Object.entries(stats.categories ?? {}).sort((a, b) => b[1] - a[1]);
  const blocked = stats.blocked ?? 0;
  const top = stats.top_blocked ?? [];
  const recent = (stats.recent ?? []).slice(0, 12);

  const test = async (event: FormEvent) => {
    event.preventDefault();
    if (name.trim()) {
      setResult(await run(() => testDns(name.trim()), 'firewall_dns_failed'));
    }
  };

  return (
    <div className="grid gap-4 cq-lg:grid-cols-2">
      <Panel title={t('dns_activity_title')} icon={<Activity className="h-4 w-4 text-primary" aria-hidden="true" />}>
        {categories.length === 0 ? (
          <Empty>{t('dns_empty')}</Empty>
        ) : (
          <ul className="flex flex-col gap-2" aria-label={t('dns_activity_title')}>
            {categories.map(([key, count]) => (
              <li key={key} className="text-xs text-on-surface">
                <div className="mb-1 flex justify-between">
                  <span className="font-semibold">{t(`dns_cat_${key}`)}</span>
                  <span className="tabular-nums text-on-surface-variant">{compact(count, lang)}</span>
                </div>
                <div className="h-2 overflow-hidden rounded-full bg-surface-container-high">
                  <div className={`h-full rounded-full ${BAR[key] ?? 'bg-primary'}`} style={{ width: `${Math.max(3, percent(count, blocked))}%`, transition: 'width 700ms ease' }} />
                </div>
              </li>
            ))}
          </ul>
        )}
        {top.length > 0 ? (
          <>
            <h3 className="mb-2 mt-4 text-xs font-bold uppercase tracking-wider text-on-surface-variant">{t('dns_top_blocked')}</h3>
            <List>
              {top.slice(0, 6).map((item) => (
                <Row key={item.name} actions={<Pill tone="rose">{compact(item.count, lang)}</Pill>}>
                  <span className="break-all font-mono text-xs">{item.name}</span>
                </Row>
              ))}
            </List>
          </>
        ) : null}
      </Panel>
      <Panel title={t('dns_test_title')} icon={<FlaskConical className="h-4 w-4 text-primary" aria-hidden="true" />}>
        <form onSubmit={test} className="flex flex-wrap gap-2">
          <input className={`${inputClass} flex-1`} value={name} onChange={(event) => setName(event.target.value)} placeholder={t('dns_test_placeholder')} aria-label={t('dns_test_title')} autoComplete="off" spellCheck={false} />
          <Btn type="submit" tone="cyan" busy={busy} disabled={!name.trim()}>{t('dns_test_run')}</Btn>
        </form>
        {result ? (
          <p role="status" className={`mt-3 rounded-2xl px-3 py-2 text-sm font-semibold ${result.blocked ? 'bg-error-container text-on-error-container' : 'bg-success-container text-on-success-container'}`}>
            {result.blocked ? t('dns_test_blocked', { name: result.name }) : t('dns_test_allowed', { name: result.name, addresses: result.addresses.join(', ') || '—' })}
          </p>
        ) : null}
        <h3 className="mb-2 mt-4 text-xs font-bold uppercase tracking-wider text-on-surface-variant">{t('dns_recent')}</h3>
        {recent.length === 0 ? (
          <Empty>{t('dns_empty')}</Empty>
        ) : (
          <List>
            {recent.map((entry) => (
              <Row key={`${entry.at}-${entry.client}-${entry.name}-${entry.action}`} actions={<Pill tone={ACTION_TONE[actionKind(entry.action)] ?? 'slate'}>{t(`dns_action_${actionKind(entry.action)}`)}</Pill>}>
                <span className="break-all font-mono text-xs">{entry.name}</span>
                <p className="text-[11px] text-on-surface-variant">{formatTime(entry.at, lang)} · {entry.client}</p>
              </Row>
            ))}
          </List>
        )}
      </Panel>
    </div>
  );
};
