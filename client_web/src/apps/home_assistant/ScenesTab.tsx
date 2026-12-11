import React from 'react';
import { Panel, Btn, Empty } from '../shared/kit';
import { Layers } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const ScenesTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { t, busy, handleControl, sceneEntities } = s;
  return (
    <Panel
      title={t('tab_scenes')}
      icon={<Layers className="h-4 w-4 text-cyan-600" aria-hidden="true" />}
    >
      {sceneEntities.length === 0 ? (
        <Empty>Nessuna scena configurata in Home Assistant</Empty>
      ) : (
        <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-2 cq-md:grid-cols-3">
          {sceneEntities.map((scene) => (
            <div
              key={scene.entity_id}
              className="flex items-center justify-between rounded-2xl border border-slate-200 bg-white/80 p-3.5"
            >
              <div className="min-w-0 flex-1">
                <h4 className="truncate text-sm font-bold text-slate-800">{scene.name}</h4>
                <p className="font-mono text-[10px] text-slate-500">{scene.entity_id}</p>
              </div>
              <Btn
                tone="cyan"
                busy={busy}
                onClick={() => handleControl(scene.entity_id, 'turn_on')}
              >
                {t('activate')}
              </Btn>
            </div>
          ))}
        </div>
      )}
    </Panel>
  );
};
