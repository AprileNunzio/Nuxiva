import React from 'react';
import { Panel, Btn, Row, List, Empty } from '../shared/kit';
import { Play, Power } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const AutomationsTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { t, busy, automations, handleToggleAuto, handleRunAuto } = s;
  return (
    <Panel
      title={t('tab_automations')}
      icon={<Play className="h-4 w-4 text-cyan-600" aria-hidden="true" />}
    >
      {automations.length === 0 ? (
        <Empty>Nessuna automazione trovata in Home Assistant</Empty>
      ) : (
        <List>
          {automations.map((auto) => {
            const isOn = auto.state === 'on';
            return (
              <Row
                key={auto.entity_id}
                actions={
                  <div className="flex items-center gap-2">
                    <Btn
                      tone={isOn ? 'emerald' : 'slate'}
                      busy={busy}
                      onClick={() => handleToggleAuto(auto)}
                      title="Attiva / Disattiva"
                    >
                      <Power className="h-3.5 w-3.5" aria-hidden="true" />
                      {isOn ? 'Attiva' : 'Spenta'}
                    </Btn>
                    <Btn
                      tone="cyan"
                      busy={busy}
                      onClick={() => handleRunAuto(auto)}
                      title={t('run_now')}
                    >
                      <Play className="h-3.5 w-3.5" aria-hidden="true" />
                      {t('run_now')}
                    </Btn>
                  </div>
                }
              >
                <div>
                  <div className="font-bold text-slate-900">{auto.alias}</div>
                  {auto.description ? (
                    <div className="text-xs text-slate-500">{auto.description}</div>
                  ) : null}
                  <div className="font-mono text-[10px] text-slate-500">
                    {auto.entity_id} {auto.last_triggered ? `· Ultima: ${auto.last_triggered}` : ''}
                  </div>
                </div>
              </Row>
            );
          })}
        </List>
      )}
    </Panel>
  );
};
