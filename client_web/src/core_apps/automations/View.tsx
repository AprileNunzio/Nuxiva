import React, { useState } from 'react';
import { History, Workflow, Square } from 'lucide-react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { AppFrame, Btn, Empty, List, Loading, OSFilterTabs, Panel, Pill, Row, Stat, StatRow, Unreachable, formatTime } from '../shared/kit';
import { asList } from '../shared/http';
import { useAction, useResource } from '../shared/useResource';
import { fromTemplate, stopRun } from './api';
import { AutomationList, kindOf } from './components/AutomationList';
import { Composer } from './components/Composer';
import { StewardPanel } from './components/StewardPanel';
import { AutomationKind, AutomationTemplate, AutomationsOverview } from './types';

const KINDS: readonly AutomationKind[] = ['user', 'temporary', 'system'];

export const View: React.FC = () => {
  const { t, lang } = useScopedI18n('core_apps/automations');
  const { data, error, loading, reload } = useResource<AutomationsOverview>('/api/automations', 4000);
  const catalog = useResource<{ templates: AutomationTemplate[] }>('/api/automations/catalog');
  const { busy, run } = useAction(reload);
  const [kind, setKind] = useState<AutomationKind>('user');

  if (loading && !data) {
    return <Loading label={t('loading')} />;
  }
  if (!data) {
    return <Unreachable label={t(error ? 'unreachable' : 'loading')} />;
  }

  const templates = asList<AutomationTemplate>(catalog.data?.templates);
  const tabs = KINDS.map((id) => ({ id, label: t(`kind_${id}`), count: data.automations.filter((item) => kindOf(item) === id).length }));

  return (
    <AppFrame title={t('title')} description={t('description')} onReload={reload}>
      <StatRow>
        <Stat label={t('stat_engine')} value={data.enabled ? t('on') : t('off')} tone={data.enabled ? 'emerald' : 'slate'} />
        <Stat label={t('stat_total')} value={data.automations.length} />
        <Stat label={t('stat_enabled')} value={data.automations.filter((item) => item.enabled).length} tone="emerald" />
        <Stat label={t('stat_running')} value={data.active.length} tone="amber" />
      </StatRow>
      <div className="grid gap-4 cq-lg:grid-cols-[minmax(0,1.5fr)_minmax(0,1fr)]">
        <Panel title={t('list_title')} icon={<Workflow className="h-4 w-4 text-amber-500" aria-hidden="true" />}>
          <OSFilterTabs options={tabs} selected={kind} onSelect={(id) => setKind(id as AutomationKind)} ariaLabel={t('list_title')} />
          <p className="mb-3 text-xs text-muted-foreground">{t(`about_${kind}`)}</p>
          <AutomationList items={data.automations.filter((item) => kindOf(item) === kind)} kind={kind} busy={busy} lang={lang} t={t} run={run} />
        </Panel>
        <div className="flex min-w-0 flex-col gap-4">
          <StewardPanel steward={data.steward} lang={lang} t={t} />
          <Composer busy={busy} t={t} run={run} />
          {templates.length > 0 ? (
            <Panel title={t('templates_title')}>
              <List>
                {templates.map((template) => (
                  <Row key={template.index} actions={<Btn busy={busy} onClick={() => void run(() => fromTemplate(template.index), 'automations_template_failed')}>{t('use')}</Btn>}>
                    <b className="text-foreground">{template.name}</b>
                    <p className="text-xs text-muted-foreground">{template.description}</p>
                  </Row>
                ))}
              </List>
            </Panel>
          ) : null}
        </div>
      </div>
      <Panel title={t('runs_title')} icon={<History className="h-4 w-4 text-primary" aria-hidden="true" />}>
        {data.active.length + data.recent.length === 0 ? (
          <Empty>{t('runs_empty')}</Empty>
        ) : (
          <List>
            {[...data.active, ...data.recent].map((item) => (
              <Row
                key={item.id}
                actions={
                  item.ended === null ? (
                    <Btn tone="rose" busy={busy} onClick={() => void run(() => stopRun(item.id), 'automations_stop_failed')} title={t('stop')}>
                      <Square className="h-3.5 w-3.5" aria-hidden="true" />
                    </Btn>
                  ) : undefined
                }
              >
                <b className="text-foreground">{item.name}</b>
                <Pill tone={item.error ? 'rose' : item.ended === null ? 'amber' : 'emerald'}>{item.status}</Pill>
                <span className="ml-2 text-[11px] text-muted-foreground">{formatTime(item.started, lang)} · {t('steps', { n: item.steps })} · {item.ms} ms</span>
                {item.error ? <p className="text-xs text-destructive">{item.error}</p> : null}
              </Row>
            ))}
          </List>
        )}
      </Panel>
    </AppFrame>
  );
};

export default View;
