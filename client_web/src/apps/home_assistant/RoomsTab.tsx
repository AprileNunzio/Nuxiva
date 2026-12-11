import React from 'react';
import { Panel, Pill, Btn } from '../shared/kit';
import { Home, RefreshCw, ExternalLink } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const RoomsTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { openApp, t, busy, rooms, handleSyncPlaces } = s;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-slate-200 bg-slate-50/60 p-3">
        <div>
          <h3 className="text-sm font-bold text-slate-800">{t('tab_rooms')}</h3>
          <p className="text-xs text-slate-500">
            Integrazione bidirezionale con l'applicazione Gestione Piani e Stanze (Places)
          </p>
        </div>
        <div className="flex items-center gap-2">
          <Btn tone="cyan" busy={busy} onClick={handleSyncPlaces} title={t('sync_places')}>
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            {t('sync_places')}
          </Btn>
          <Btn tone="slate" onClick={() => openApp?.({ appId: 'places' })} title={t('open_places_app')}>
            <ExternalLink className="h-3.5 w-3.5" aria-hidden="true" />
            {t('open_places_app')}
          </Btn>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 cq-md:grid-cols-2 cq-xl:grid-cols-3">
        {rooms.map((room) => (
          <Panel
            key={room.area_id}
            title={room.name}
            icon={<Home className="h-4 w-4 text-cyan-600" aria-hidden="true" />}
            actions={
              <Pill tone={room.occupied ? 'emerald' : 'slate'}>
                {room.occupied ? t('occupied') : t('free')}
              </Pill>
            }
          >
            <div className="space-y-3">
              {room.floor_name ? (
                <div className="text-xs font-semibold text-slate-500">
                  Piano: <span className="text-slate-800">{room.floor_name}</span>
                </div>
              ) : null}

              <div className="grid grid-cols-2 gap-2">
                <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-2 text-center">
                  <div className="text-[10px] font-semibold text-slate-500 uppercase">{t('temperature')}</div>
                  <div className="font-mono text-sm font-bold text-amber-700">
                    {room.temperature !== undefined ? `${room.temperature} °C` : '—'}
                  </div>
                </div>
                <div className="rounded-xl border border-slate-200 bg-slate-50/60 p-2 text-center">
                  <div className="text-[10px] font-semibold text-slate-500 uppercase">{t('humidity')}</div>
                  <div className="font-mono text-sm font-bold text-cyan-700">
                    {room.humidity !== undefined ? `${room.humidity} %` : '—'}
                  </div>
                </div>
              </div>

              <div className="rounded-xl border border-slate-200/80 bg-slate-50/40 p-2.5">
                <div className="mb-1.5 flex items-center justify-between text-xs font-semibold text-slate-500">
                  <span>Dispositivi ({room.entities_count})</span>
                </div>
                <div className="max-h-36 overflow-y-auto space-y-1">
                  {room.entities.map((e) => (
                    <div
                      key={e.entity_id}
                      className="flex items-center justify-between text-[11px] text-slate-600"
                    >
                      <span className="truncate">{e.name}</span>
                      <span
                        className={`font-mono text-[10px] ${
                          e.state === 'on' ? 'text-emerald-600' : 'text-slate-500'
                        }`}
                      >
                        {e.state}
                      </span>
                    </div>
                  ))}
                </div>
              </div>
            </div>
          </Panel>
        ))}
      </div>
    </div>
  );
};
