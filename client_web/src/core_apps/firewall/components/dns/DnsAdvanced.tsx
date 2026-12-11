import React, { FormEvent, useState } from 'react';
import { SlidersHorizontal } from 'lucide-react';
import { Btn, Field, List, Panel, Row, Toggle, inputClass } from '../../../shared/kit';
import { saveDnsConfig } from '../../api';
import { DnsConfig } from '../../types';
import { Run, Translate } from '../shared';
import { lines } from './format';

interface Props {
  readonly config: DnsConfig;
  readonly busy: boolean;
  readonly t: Translate;
  readonly run: Run;
}

const MODES = ['nxdomain', 'sinkhole', 'refused'] as const;
const TOGGLES = ['rebinding_protection', 'cname_inspection', 'log_queries'] as const;
const area = `${inputClass} min-h-[5rem] font-mono text-xs`;

export const DnsAdvanced: React.FC<Props> = ({ config, busy, t, run }) => {
  const [mode, setMode] = useState(config.mode);
  const [upstreams, setUpstreams] = useState(config.upstreams.join('\n'));
  const [allow, setAllow] = useState(config.allow.join('\n'));
  const [deny, setDeny] = useState(config.deny.join('\n'));
  const [clients, setClients] = useState(config.clients.join('\n'));
  const [rate, setRate] = useState(config.rate_per_sec);

  const submit = (event: FormEvent) => {
    event.preventDefault();
    void run(
      () => saveDnsConfig({ mode, upstreams: lines(upstreams), allow: lines(allow), deny: lines(deny), clients: lines(clients), rate_per_sec: rate }),
      'firewall_dns_failed',
    );
  };

  return (
    <Panel title={t('dns_adv_title')} icon={<SlidersHorizontal className="h-4 w-4 text-primary" aria-hidden="true" />}>
      <details>
        <summary className="cursor-pointer text-sm font-semibold text-on-surface">{t('dns_adv_open')}</summary>
        <form onSubmit={submit} className="mt-4 grid gap-4 cq-lg:grid-cols-2">
          <Field label={t('dns_mode')}>
            <select className={inputClass} value={mode} onChange={(event) => setMode(event.target.value)}>
              {MODES.map((item) => (
                <option key={item} value={item}>{t(`dns_mode_${item}`)}</option>
              ))}
            </select>
          </Field>
          <Field label={t('dns_rate', { n: rate })}>
            <input type="range" min={5} max={1000} step={5} value={rate} onChange={(event) => setRate(Number(event.target.value))} className="w-full accent-primary" />
          </Field>
          <Field label={t('dns_upstreams')}>
            <textarea className={area} value={upstreams} onChange={(event) => setUpstreams(event.target.value)} spellCheck={false} />
          </Field>
          <Field label={t('dns_clients')}>
            <textarea className={area} value={clients} onChange={(event) => setClients(event.target.value)} spellCheck={false} placeholder="192.168.1.0/24" />
          </Field>
          <Field label={t('dns_allow')}>
            <textarea className={area} value={allow} onChange={(event) => setAllow(event.target.value)} spellCheck={false} />
          </Field>
          <Field label={t('dns_deny')}>
            <textarea className={area} value={deny} onChange={(event) => setDeny(event.target.value)} spellCheck={false} />
          </Field>
          <div className="cq-lg:col-span-2">
            <List>
              {TOGGLES.map((key) => (
                <Row key={key} actions={<Toggle checked={config[key]} disabled={busy} label={t(`dns_${key}`)} onChange={(value) => void run(() => saveDnsConfig({ [key]: value }), 'firewall_dns_failed')} />}>
                  {t(`dns_${key}`)}
                </Row>
              ))}
            </List>
          </div>
          <div className="cq-lg:col-span-2">
            <Btn type="submit" tone="cyan" busy={busy}>{t('dns_save')}</Btn>
          </div>
        </form>
      </details>
    </Panel>
  );
};
