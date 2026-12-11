import React from 'react';
import { ShieldCheck } from 'lucide-react';
import { Empty, List, Panel, Row, formatTime } from '../../shared/kit';
import { StewardView } from '../types';

type Translate = (key: string, params?: Record<string, string | number>) => string;

export const StewardPanel: React.FC<{ readonly steward?: StewardView; readonly lang: string; readonly t: Translate }> = ({ steward, lang, t }) => (
  <Panel title={t('steward_title')} icon={<ShieldCheck className="h-4 w-4 text-emerald-500" aria-hidden="true" />}>
    <p className="mb-3 text-xs text-muted-foreground">{t('steward_description')}</p>
    {steward?.last_sweep ? <p className="mb-2 text-[11px] text-muted-foreground">{t('steward_last', { at: formatTime(steward.last_sweep, lang) })}</p> : null}
    {steward && steward.journal.length > 0 ? (
      <List>
        {steward.journal.slice(0, 8).map((entry) => (
          <Row key={`${entry.at}-${entry.name}`}>
            <b className="text-foreground">{entry.action}</b>
            <span className="ml-2 text-xs text-muted-foreground">{entry.name}</span>
            <span className="ml-2 text-[11px] text-muted-foreground">{formatTime(entry.at, lang)}</span>
          </Row>
        ))}
      </List>
    ) : (
      <Empty>{t('steward_idle')}</Empty>
    )}
  </Panel>
);
