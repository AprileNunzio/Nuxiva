import React from 'react';
import { Panel, Btn, Row, List, Empty } from '../shared/kit';
import { Zap, Sliders, MessageSquare } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const EnergyTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { t, energy, assistResult, assistBusy, handleAskAssist } = s;
  return (
    <div className="space-y-4">
      <Panel
        title={t('energy_overview')}
        icon={<Zap className="h-4 w-4 text-amber-600" aria-hidden="true" />}
        actions={
          <Btn
            tone="cyan"
            onClick={() => handleAskAssist('quanto sta assorbendo tutta la casa?')}
            busy={assistBusy}
          >
            <MessageSquare className="h-3.5 w-3.5" aria-hidden="true" />
            {t('quick_test_energy')}
          </Btn>
        }
      >
        <div className="grid grid-cols-1 gap-4 cq-md:grid-cols-3">
          <div className="rounded-2xl border border-amber-500/40 bg-gradient-to-br from-amber-950/40 to-slate-50 p-4 text-center">
            <div className="text-xs font-semibold uppercase tracking-wider text-amber-700">
              {t('instant_power')}
            </div>
            <div className="mt-2 font-mono text-3xl font-black text-amber-600">
              {energy?.summary.total_power_w ?? '—'} <span className="text-lg">W</span>
            </div>
            <div className="mt-1 text-[11px] text-slate-500">Potenza istantanea assorbita</div>
          </div>

          <div className="rounded-2xl border border-emerald-500/40 bg-gradient-to-br from-emerald-950/40 to-slate-50 p-4 text-center">
            <div className="text-xs font-semibold uppercase tracking-wider text-emerald-700">
              {t('solar_power')}
            </div>
            <div className="mt-2 font-mono text-3xl font-black text-emerald-600">
              {energy?.summary.total_solar_w ?? '—'} <span className="text-lg">W</span>
            </div>
            <div className="mt-1 text-[11px] text-slate-500">Impianto fotovoltaico / solare</div>
          </div>

          <div className="rounded-2xl border border-cyan-500/40 bg-gradient-to-br from-cyan-950/40 to-slate-50 p-4 text-center">
            <div className="text-xs font-semibold uppercase tracking-wider text-cyan-700">
              {t('net_power')}
            </div>
            <div className="mt-2 font-mono text-3xl font-black text-cyan-600">
              {energy?.summary.net_power_w ?? '—'} <span className="text-lg">W</span>
            </div>
            <div className="mt-1 text-[11px] text-slate-500">
              {energy?.summary.net_power_w == null ? t('data_unavailable') : energy.summary.net_power_w >= 0 ? 'Prelievo da rete' : 'Immissione in rete'}
            </div>
          </div>
        </div>

        {assistResult ? (
          <div className="mt-4 rounded-xl border border-amber-500/50 bg-amber-950/40 p-3.5">
            <div className="text-xs font-bold text-amber-700">Risposta Assist / Sensore Reale:</div>
            <div className="mt-1 text-sm font-semibold text-slate-900">{assistResult.speech}</div>
            {assistResult.source ? (
              <div className="mt-1 font-mono text-[10px] text-slate-500">
                Sorgente: {assistResult.source}
              </div>
            ) : null}
          </div>
        ) : null}
      </Panel>

      <Panel
        title={t('consumption_breakdown')}
        icon={<Sliders className="h-4 w-4 text-slate-500" aria-hidden="true" />}
      >
        {(!energy || energy.power_sensors.length === 0) ? (
          <Empty>Nessun sensore di potenza rilevato</Empty>
        ) : (
          <List>
            {energy.power_sensors.map((s) => (
              <Row
                key={s.entity_id}
                actions={
                  <div className="font-mono text-sm font-bold text-amber-600">
                    {s.power_w != null ? `${s.power_w} W` : s.state == null ? t('data_unavailable') : `${s.raw_state || ''} ${s.unit}`}
                  </div>
                }
              >
                <div>
                  <div className="font-semibold text-slate-800">{s.name}</div>
                  <div className="font-mono text-[10px] text-slate-500">{s.entity_id}</div>
                </div>
              </Row>
            ))}
          </List>
        )}
      </Panel>
    </div>
  );
};
