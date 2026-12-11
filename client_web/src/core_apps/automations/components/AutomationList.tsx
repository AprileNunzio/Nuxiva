import React from 'react';
import { Copy, Play, Trash2 } from 'lucide-react';
import { Btn, Empty, List, Pill, Row, Toggle, formatTime } from '../../shared/kit';
import { deleteAutomation, duplicateAutomation, runAutomation, toggleAutomation } from '../api';
import { Automation, AutomationKind } from '../types';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly items: readonly Automation[];
  readonly kind: AutomationKind;
  readonly busy: boolean;
  readonly lang: string;
  readonly t: Translate;
  readonly run: <R>(task: () => Promise<R>, code?: string) => Promise<R | null>;
}

const TONE: Readonly<Record<AutomationKind, 'slate' | 'cyan' | 'amber'>> = { system: 'slate', user: 'cyan', temporary: 'amber' };

export const kindOf = (item: Automation): AutomationKind => item.kind ?? 'user';

export const AutomationList: React.FC<Props> = ({ items, kind, busy, lang, t, run }) => {
  if (items.length === 0) {
    return <Empty>{t(`empty_${kind}`)}</Empty>;
  }
  return (
    <List>
      {items.map((item) => (
        <Row
          key={item.id}
          actions={
            <>
              <Toggle checked={item.enabled} disabled={busy} label={t('enabled')} onChange={(value) => void run(() => toggleAutomation(item.id, value), 'automations_toggle_failed')} />
              <Btn tone="emerald" busy={busy} onClick={() => void run(() => runAutomation(item.id), 'automations_run_failed')} title={t('run')}>
                <Play className="h-3.5 w-3.5" aria-hidden="true" />
              </Btn>
              {kind !== 'temporary' ? (
                <Btn tone="slate" busy={busy} onClick={() => void run(() => duplicateAutomation(item.id), 'automations_duplicate_failed')} title={t('duplicate')}>
                  <Copy className="h-3.5 w-3.5" aria-hidden="true" />
                </Btn>
              ) : null}
              {kind !== 'system' ? (
                <Btn tone="rose" busy={busy} onClick={() => void run(() => deleteAutomation(item.id), 'automations_delete_failed')} title={t('delete')}>
                  <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                </Btn>
              ) : null}
            </>
          }
        >
          <b className="text-foreground">{item.name}</b>
          <Pill tone={TONE[kind]}>{t(`kind_${kind}`)}</Pill>
          {item.description ? <p className="text-xs text-muted-foreground">{item.description}</p> : null}
          <p className="mt-1 text-[11px] text-muted-foreground">
            {t('runs', { n: item.runs ?? 0 })}
            {item.last_run ? ` · ${formatTime(item.last_run, lang)} · ${item.last_status ?? ''}` : ''}
            {item.expires ? ` · ${t('expires', { at: formatTime(item.expires, lang) })}` : ''}
            {item.last_error ? ` · ${item.last_error}` : ''}
          </p>
        </Row>
      ))}
    </List>
  );
};
