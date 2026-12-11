import React from 'react';
import { Info } from 'lucide-react';
import { Loading, Panel, Unreachable } from '../../../shared/kit';
import { useAction, useResource } from '../../../shared/useResource';
import { setDnsService } from '../../api';
import { DnsStatus } from '../../types';
import { Translate } from '../shared';
import { DnsActivity } from './DnsActivity';
import { DnsAdvanced } from './DnsAdvanced';
import { DnsHero } from './DnsHero';
import { DnsLists } from './DnsLists';

interface Props {
  readonly lang: string;
  readonly t: Translate;
}

export const DnsPanel: React.FC<Props> = ({ lang, t }) => {
  const { data, error, loading, reload } = useResource<DnsStatus>('/api/firewall/dns', 4000);
  const { busy, run } = useAction(reload);

  if (loading && !data) {
    return <Loading label={t('loading')} />;
  }
  if (!data) {
    return <Unreachable label={t(error ? 'unreachable' : 'loading')} />;
  }

  return (
    <div className="flex flex-col gap-4">
      <DnsHero status={data} busy={busy} lang={lang} t={t} onToggle={(value) => void run(() => setDnsService(value), 'firewall_dns_failed')} />
      {data.running ? (
        <Panel title={t('dns_setup_title')} icon={<Info className="h-4 w-4 text-primary" aria-hidden="true" />}>
          <p className="text-sm text-on-surface-variant">{t('dns_setup_body', { address: data.address || '—' })}</p>
        </Panel>
      ) : null}
      <DnsActivity stats={data.stats} busy={busy} lang={lang} t={t} run={run} />
      <DnsLists status={data} busy={busy} lang={lang} t={t} run={run} />
      <DnsAdvanced key={JSON.stringify(data.config)} config={data.config} busy={busy} t={t} run={run} />
    </div>
  );
};
