import React from 'react';
import { ShieldAlert } from 'lucide-react';
import { Btn, Empty, List, Panel, Pill, Row } from '../../shared/kit';
import { McpConsent } from '../types';
import { Translate } from './shared';

interface Props {
  readonly consents: readonly McpConsent[];
  readonly busy: boolean;
  readonly t: Translate;
  readonly onDecide: (id: string, approve: boolean) => void;
}

export const ConsentsPanel: React.FC<Props> = ({ consents, busy, t, onDecide }) => (
  <Panel
    title={t('consents_title')}
    icon={<ShieldAlert className="h-4 w-4 text-primary" aria-hidden="true" />}
    actions={consents.length > 0 ? <Pill tone="amber">{t('consents_waiting', { n: consents.length })}</Pill> : null}
  >
    <p className="mb-2 text-xs text-on-surface-variant">{t('consents_hint')}</p>
    {consents.length === 0 ? (
      <Empty>{t('consents_empty')}</Empty>
    ) : (
      <List>
        {consents.map((item) => (
          <Row
            key={item.id}
            actions={
              <div className="flex flex-wrap gap-2">
                <Btn tone="emerald" busy={busy} onClick={() => onDecide(item.id, true)}>
                  {t('consent_approve')}
                </Btn>
                <Btn tone="rose" busy={busy} onClick={() => onDecide(item.id, false)}>
                  {t('consent_deny')}
                </Btn>
              </div>
            }
          >
            <b className="font-mono text-xs">{item.tool}</b>
            <span className="ml-2 text-[11px] text-on-surface-variant">{t('consent_from', { client: item.label, s: item.expires_in })}</span>
            <dl className="mt-1 grid gap-x-2 text-[11px] text-on-surface-variant cq-sm:grid-cols-[auto_minmax(0,1fr)]">
              {Object.entries(item.args).map(([key, value]) => (
                <React.Fragment key={key}>
                  <dt className="font-mono">{key}</dt>
                  <dd className="break-all">{value}</dd>
                </React.Fragment>
              ))}
            </dl>
          </Row>
        ))}
      </List>
    )}
  </Panel>
);
