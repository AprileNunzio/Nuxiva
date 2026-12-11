import React from 'react';
import { Panel, Btn } from '../shared/kit';
import { Settings, ExternalLink } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const SettingsTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { openApp, t, overview, entities } = s;
  return (
    <Panel
      title={t('connection_info')}
      icon={<Settings className="h-4 w-4 text-slate-500" aria-hidden="true" />}
      actions={
        <Btn
          tone="cyan"
          onClick={() => openApp?.({ appId: 'features_hub', initialPayload: { featureId: 'home_assistant' } })}
        >
          <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
          {t('open_control_panel')}
        </Btn>
      }
    >
      <div className="space-y-3">
        <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-2">
          <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
            <div className="text-[10px] font-semibold uppercase text-slate-500">{t('ha_url')}</div>
            <div className="mt-1 font-mono text-xs font-bold text-slate-800">
              {overview?.url || '—'}
            </div>
          </div>

          <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
            <div className="text-[10px] font-semibold uppercase text-slate-500">{t('ha_version')}</div>
            <div className="mt-1 font-mono text-xs font-bold text-slate-800">
              {overview?.ha_version || '—'}
            </div>
          </div>

          <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
            <div className="text-[10px] font-semibold uppercase text-slate-500">{t('total_entities')}</div>
            <div className="mt-1 font-mono text-xs font-bold text-slate-800">
              {overview?.entities_count ?? entities.length}
            </div>
          </div>

          <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-3">
            <div className="text-[10px] font-semibold uppercase text-slate-500">{t('total_devices')}</div>
            <div className="mt-1 font-mono text-xs font-bold text-slate-800">
              {overview?.devices_count ?? 0}
            </div>
          </div>
        </div>

      </div>
    </Panel>
  );
};
