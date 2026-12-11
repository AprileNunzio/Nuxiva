import React from 'react';
import { Pill, Btn, Empty, inputClass } from '../shared/kit';
import { Home, Search, Thermometer, Power } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const DevicesTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { t, busy, areas, search, setSearch, domainFilter, setDomainFilter, roomFilter, setRoomFilter, handleControl, filteredEntities, areaNameMap } = s;
  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center gap-3 rounded-2xl border border-slate-200 bg-slate-50/60 p-3">
        <div className="relative min-w-[200px] flex-1">
          <Search className="absolute left-3 top-2.5 h-4 w-4 text-slate-500" aria-hidden="true" />
          <input
            type="text"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('search_placeholder')}
            className={`${inputClass} pl-9`}
          />
        </div>
        <select
          value={domainFilter}
          onChange={(e) => setDomainFilter(e.target.value)}
          className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-xs text-slate-800"
        >
          <option value="all">{t('filter_domain_all')}</option>
          <option value="light">{t('filter_domain_light')}</option>
          <option value="switch">{t('filter_domain_switch')}</option>
          <option value="climate">{t('filter_domain_climate')}</option>
          <option value="cover">{t('filter_domain_cover')}</option>
          <option value="sensor">{t('filter_domain_sensor')}</option>
          <option value="media_player">{t('filter_domain_media_player')}</option>
        </select>
        <select
          value={roomFilter}
          onChange={(e) => setRoomFilter(e.target.value)}
          className="rounded-xl border border-slate-300 bg-white px-3 py-2 text-xs text-slate-800"
        >
          <option value="all">{t('filter_room_all')}</option>
          {areas.map((a) => (
            <option key={a.area_id} value={a.area_id}>
              {a.name}
            </option>
          ))}
        </select>
      </div>

      {filteredEntities.length === 0 ? (
        <Empty>{t('no_devices')}</Empty>
      ) : (
        <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-2 cq-lg:grid-cols-3 cq-xl:grid-cols-4">
          {filteredEntities.map((entity) => {
            const isOn = entity.state === 'on';
            const isControllable = entity.controllable;
            const areaName = entity.area_id ? areaNameMap.get(entity.area_id) || entity.area_id : '';

            return (
              <div
                key={entity.entity_id}
                className="flex flex-col justify-between rounded-2xl border border-slate-200 bg-gradient-to-br from-white/80 to-slate-50 p-4 shadow-sm"
              >
                <div>
                  <div className="flex items-start justify-between gap-2">
                    <div className="min-w-0 flex-1">
                      <h3 className="truncate text-sm font-bold text-slate-900" title={entity.name}>
                        {entity.name}
                      </h3>
                      <p className="truncate font-mono text-[11px] text-slate-500" title={entity.entity_id}>
                        {entity.entity_id}
                      </p>
                    </div>
                    <Pill
                      tone={
                        isOn
                          ? 'emerald'
                          : entity.state === 'unavailable'
                          ? 'rose'
                          : 'slate'
                      }
                    >
                      {entity.state}
                    </Pill>
                  </div>

                  {areaName ? (
                    <div className="mt-2 inline-flex items-center gap-1 rounded-md border border-slate-200 bg-slate-50/80 px-2 py-0.5 text-[10px] font-medium text-slate-500">
                      <Home className="h-3 w-3 text-cyan-600" aria-hidden="true" />
                      {areaName}
                    </div>
                  ) : null}

                  <div className="mt-2 space-y-1 text-[11px] text-slate-500">
                    {entity.attrs.temperature !== undefined ? (
                      <div className="flex items-center gap-1">
                        <Thermometer className="h-3.5 w-3.5 text-amber-600" aria-hidden="true" />
                        <span>{String(entity.attrs.temperature)} °C</span>
                      </div>
                    ) : null}
                    {entity.attrs.brightness !== undefined ? (
                      <div className="flex items-center gap-1">
                        <span>Luminosità: {Math.round((Number(entity.attrs.brightness) / 255) * 100)}%</span>
                      </div>
                    ) : null}
                  </div>
                </div>

                {isControllable ? (
                  <div className="mt-3 flex items-center gap-2 border-t border-slate-200/80 pt-2.5">
                    {entity.domain === 'light' || entity.domain === 'switch' ? (
                      <button
                        type="button"
                        disabled={busy}
                        onClick={() =>
                          handleControl(entity.entity_id, isOn ? 'turn_off' : 'turn_on')
                        }
                        className={`flex flex-1 items-center justify-center gap-1.5 rounded-xl border py-1.5 text-xs font-semibold transition ${
                          isOn
                            ? 'border-emerald-500/50 bg-emerald-500/20 text-emerald-800 hover:brightness-125'
                            : 'border-slate-300 bg-white text-slate-600 hover:border-cyan-500 hover:text-cyan-800'
                        }`}
                      >
                        <Power className="h-3.5 w-3.5" aria-hidden="true" />
                        {isOn ? t('turn_off') : t('turn_on')}
                      </button>
                    ) : null}

                    {entity.domain === 'cover' ? (
                      <>
                        <Btn
                          tone="slate"
                          busy={busy}
                          onClick={() => handleControl(entity.entity_id, 'open_cover')}
                        >
                          {t('open')}
                        </Btn>
                        <Btn
                          tone="slate"
                          busy={busy}
                          onClick={() => handleControl(entity.entity_id, 'close_cover')}
                        >
                          {t('close')}
                        </Btn>
                      </>
                    ) : null}

                    {entity.domain === 'climate' ? (
                      <div className="flex flex-1 items-center gap-1">
                        <Btn
                          tone="cyan"
                          busy={busy}
                          onClick={() =>
                            handleControl(entity.entity_id, 'set_temperature', {
                              temperature: ((entity.attrs.temperature as number) || 20) + 0.5,
                            })
                          }
                        >
                          +0.5°
                        </Btn>
                        <Btn
                          tone="slate"
                          busy={busy}
                          onClick={() =>
                            handleControl(entity.entity_id, 'set_temperature', {
                              temperature: ((entity.attrs.temperature as number) || 20) - 0.5,
                            })
                          }
                        >
                          -0.5°
                        </Btn>
                      </div>
                    ) : null}
                  </div>
                ) : null}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
};
