import { AppFrame, Panel, Stat, StatRow, Pill, Btn, Loading } from '../shared/kit';
import { ConnectionPanel } from './components/ConnectionPanel';
import { Home, Zap, Sliders, Play, RefreshCw, Settings, Layers, MessageSquare } from 'lucide-react';
import { useHomeAssistantView } from './useHomeAssistantView';
import { AssistTab } from './AssistTab';
import { AutomationsTab } from './AutomationsTab';
import { DevicesTab } from './DevicesTab';
import { EnergyTab } from './EnergyTab';
import { RoomsTab } from './RoomsTab';
import { ScenesTab } from './ScenesTab';
import { SettingsTab } from './SettingsTab';

export function View() {
  const s = useHomeAssistantView();
  const { openApp, t, tab, setTab, loading, busy, actionMsg, overview, entities, energy, loadData, handleSync, isOnline } = s;
  if (loading && !overview) {
    return <Loading label="Caricamento Home Assistant…" />;
  }

  return (
    <AppFrame
      title={t('title')}
      description={t('description')}
      onReload={loadData}
      actions={
        <div className="flex flex-wrap items-center gap-2">
          <Pill tone={isOnline ? 'emerald' : 'rose'}>
            {isOnline ? t('status_online') : t('status_offline')}
          </Pill>
          <Btn
            tone="cyan"
            busy={busy}
            onClick={handleSync}
            title={t('sync_now')}
          >
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            <span className="hidden sm:inline">{t('sync_now')}</span>
          </Btn>
          <Btn
            tone="slate"
            onClick={() => openApp?.({ appId: 'places' })}
            title={t('open_places_app')}
          >
            <Layers className="h-3.5 w-3.5 text-cyan-700" aria-hidden="true" />
            <span className="hidden md:inline">{t('open_places_app')}</span>
          </Btn>
        </div>
      }
    >
      {actionMsg ? (
        <div className="mb-4 rounded-xl border border-cyan-500/40 bg-cyan-950/60 px-4 py-2 text-xs font-semibold text-cyan-800">
          {actionMsg}
        </div>
      ) : null}

      <StatRow>
        <Stat
          label={t('instant_power')}
          value={`${energy?.summary.total_power_w ?? '—'} W`}
          tone="amber"
        />
        <Stat
          label={t('solar_power')}
          value={`${energy?.summary.total_solar_w ?? '—'} W`}
          tone="emerald"
        />
        <Stat
          label={t('net_power')}
          value={`${energy?.summary.net_power_w ?? '—'} W`}
          tone="cyan"
        />
        <Stat
          label={t('total_devices')}
          value={overview?.devices_count ?? 0}
          tone="slate"
        />
        <Stat
          label={t('total_entities')}
          value={overview?.entities_count ?? entities.length}
          tone="purple"
        />
        <Stat
          label={t('ha_version')}
          value={overview?.ha_version || '—'}
          tone="slate"
        />
      </StatRow>

      <div className="my-4 flex flex-wrap gap-1.5 border-b border-slate-200 pb-2">
        {(
          [
            ['devices', t('tab_devices'), Sliders],
            ['rooms', t('tab_rooms'), Home],
            ['automations', t('tab_automations'), Play],
            ['scenes', t('tab_scenes'), Layers],
            ['energy', t('tab_energy'), Zap],
            ['assist', t('tab_assist'), MessageSquare],
            ['settings', t('tab_settings'), Settings],
          ] as const
        ).map(([tabKey, label, IconComponent]) => (
          <button
            key={tabKey}
            type="button"
            onClick={() => setTab(tabKey)}
            className={`inline-flex items-center gap-2 rounded-xl px-3 py-1.5 text-xs font-semibold transition ${
              tab === tabKey
                ? 'bg-cyan-500/20 text-cyan-700 ring-1 ring-cyan-500/40'
                : 'text-slate-500 hover:bg-slate-100/60 hover:text-slate-800'
            }`}
          >
            <IconComponent className="h-4 w-4" aria-hidden="true" />
            {label}
          </button>
        ))}
      </div>

      {tab === 'devices' ? (
        <DevicesTab s={s} />
      ) : null}

      {tab === 'rooms' ? (
        <RoomsTab s={s} />
      ) : null}

      {tab === 'automations' ? (
        <AutomationsTab s={s} />
      ) : null}

      {tab === 'scenes' ? (
        <ScenesTab s={s} />
      ) : null}

      {tab === 'energy' ? (
        <EnergyTab s={s} />
      ) : null}

      {tab === 'assist' ? (
        <AssistTab s={s} />
      ) : null}

      {tab === 'settings' ? (
        <SettingsTab s={s} />
      ) : null}
      {tab === 'settings' ? <ConnectionPanel t={t} onSaved={loadData} /> : null}
      {tab !== 'settings' && (overview?.status === 'not_configured' || overview?.status === 'auth_failed') ? (
        <Panel title={t('conn_title')}>
          <p className="mb-3 text-xs text-slate-500">{t(overview.status === 'auth_failed' ? 'conn_banner_auth' : 'conn_banner_missing')}</p>
          <Btn tone="cyan" onClick={() => setTab('settings')}>
            {t('conn_open')}
          </Btn>
        </Panel>
      ) : null}
    </AppFrame>
  );
}

