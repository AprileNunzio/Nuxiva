import React from 'react';
import { ShieldAlert } from 'lucide-react';
import { Btn, Empty, List, Loading, Panel, Pill, Row, Unreachable, formatTime } from '../../shared/kit';
import { useAction, useResource } from '../../shared/useResource';
import { releaseScanItem } from '../api';
import { ScanStatus } from '../types';
import { Translate } from './shared';

interface Props {
  readonly lang: string;
  readonly t: Translate;
}

const COUNTERS = ['scanned', 'blocked', 'suspicious', 'oversize'] as const;

export const ScanPanel: React.FC<Props> = ({ lang, t }) => {
  const { data, error, loading, reload } = useResource<ScanStatus>('/api/firewall/scan', 6000);
  const { busy, run } = useAction(reload);

  if (loading && !data) {
    return <Loading label={t('loading')} />;
  }
  if (!data) {
    return <Unreachable label={t(error ? 'unreachable' : 'loading')} />;
  }

  return (
    <Panel title={t('scan_title')} icon={<ShieldAlert className="h-4 w-4 text-primary" aria-hidden="true" />}>
      <p className="mb-3 text-sm text-on-surface-variant">{t('scan_subtitle')}</p>
      <div className="mb-3 flex flex-wrap gap-2">
        <Pill tone={data.engines.native ? 'emerald' : 'slate'}>{t('scan_engine_native')}</Pill>
        <Pill tone={data.engines.clamav ? 'emerald' : 'slate'}>{t('scan_engine_clamav')}</Pill>
      </div>
      <dl className="mb-4 grid grid-cols-2 gap-2 cq-lg:grid-cols-4">
        {COUNTERS.map((key) => (
          <div key={key} className="rounded-2xl bg-surface-container-high px-3 py-2">
            <dt className="text-[11px] font-bold uppercase tracking-wider text-on-surface-variant">{t(`scan_${key}`)}</dt>
            <dd className="text-xl font-extrabold tabular-nums text-on-surface">{new Intl.NumberFormat(lang).format(data.stats[key])}</dd>
          </div>
        ))}
      </dl>
      <h3 className="mb-2 text-xs font-bold uppercase tracking-wider text-on-surface-variant">{t('scan_quarantine')}</h3>
      {data.quarantine.length === 0 ? (
        <Empty>{t('scan_empty')}</Empty>
      ) : (
        <List>
          {data.quarantine.map((item) => (
            <Row key={item.id} actions={<Btn tone="slate" busy={busy} onClick={() => void run(() => releaseScanItem(item.id), 'firewall_scan_failed')}>{t('scan_delete')}</Btn>}>
              <span className="break-all text-sm font-semibold">{item.name}</span>
              <p className="text-[11px] text-on-surface-variant">{formatTime(item.at, lang)} · {item.findings.join(', ')}</p>
            </Row>
          ))}
        </List>
      )}
    </Panel>
  );
};
