import React from 'react';
import { Star, Tv, Zap } from 'lucide-react';
import { HockeyState } from './useHockeyModule';

export const HockeyScheduleStep: React.FC<{ readonly s: HockeyState }> = ({ s }) => {
  const { onOpenTvChannel, setCurrentStep, favoriteTeams, matches } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <div>
          <div className="flex items-center gap-2">
            <span className="text-xl">🏒</span>
            <h3 className="text-sm font-bold text-slate-900">Partite & Risultati Live - Periodi & Penalità</h3>
          </div>
          <p className="text-xs text-slate-600 mt-0.5">Marcature per frazione (P1, P2, P3, OT) e situazioni di Power Play</p>
        </div>
        <span className="flex items-center gap-1.5 rounded-full bg-emerald-500/20 border border-emerald-500/30 px-3 py-1 text-xs font-bold text-emerald-600">
          <span className="h-2 w-2 rounded-full bg-emerald-400 animate-ping" />
          2 Partite Live
        </span>
      </div>

      <div className="flex flex-col gap-3.5">
        {matches.map((m) => (
          <div
            key={m.id}
            className="flex flex-col gap-3 p-4 rounded-2xl border border-slate-200 bg-white/85 hover:border-slate-300 transition"
          >
            <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-4">
              <div className="flex items-center gap-4 flex-1">
                <div className="flex flex-col items-center min-w-[75px]">
                  <span
                    className={`text-xs font-bold px-2.5 py-1 rounded-lg ${
                      m.status === 'in'
                        ? 'bg-emerald-500/20 text-emerald-700 border border-emerald-500/40 animate-pulse'
                        : m.status === 'post'
                        ? 'bg-slate-100 text-slate-600'
                        : 'bg-cyan-500/20 text-cyan-700'
                    }`}
                  >
                    {m.period} · {m.clock}
                  </span>
                  <span className="text-[10px] text-slate-500 mt-1 truncate">{m.venue.split(',')[0]}</span>
                </div>

                <div className="flex-1">
                  <div className="flex items-center justify-between max-w-sm">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-bold text-slate-900">{m.home}</span>
                      {favoriteTeams.includes(m.home) && (
                        <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                      )}
                    </div>
                    <div className="flex items-center gap-3">
                      <span className="text-xs text-slate-500 font-mono">({m.sogHome} SOG)</span>
                      <span className="text-base font-black font-mono text-cyan-700">{m.homeScore}</span>
                    </div>
                  </div>

                  <div className="flex items-center justify-between max-w-sm mt-1">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-bold text-slate-900">{m.away}</span>
                      {favoriteTeams.includes(m.away) && (
                        <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                      )}
                    </div>
                    <div className="flex items-center gap-3">
                      <span className="text-xs text-slate-500 font-mono">({m.sogAway} SOG)</span>
                      <span className="text-base font-black font-mono text-cyan-700">{m.awayScore}</span>
                    </div>
                  </div>

                  {m.powerPlay && (
                    <div className="mt-2 flex items-center gap-1.5 text-[11px] font-bold text-amber-700">
                      <Zap className="h-3.5 w-3.5 text-amber-600 animate-bounce" />
                      <span>{m.powerPlay}</span>
                    </div>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => {
                    if (onOpenTvChannel) onOpenTvChannel(m.tv);
                  }}
                  className="flex items-center gap-1.5 rounded-xl bg-cyan-600 px-3.5 py-2 text-xs font-bold text-white hover:bg-cyan-500 transition shadow-md shadow-cyan-600/20"
                >
                  <Tv className="h-3.5 w-3.5" />
                  <span>Guarda su {m.tv}</span>
                </button>
                <button
                  type="button"
                  onClick={() => setCurrentStep('details')}
                  className="rounded-xl border border-slate-300 bg-slate-100 px-3 py-2 text-xs font-semibold text-slate-800 hover:text-slate-900 transition"
                >
                  Statistiche
                </button>
              </div>
            </div>

            {m.goals.length > 0 && (
              <div className="pt-2 border-t border-slate-200/80 flex flex-wrap gap-2 text-[11px] text-slate-600">
                <span className="font-semibold text-slate-500">Marcature:</span>
                {m.goals.map((g, idx) => (
                  <span key={idx} className="rounded-md bg-slate-100 px-2 py-0.5 font-mono">
                    🏒 {g.player} ({g.period} {g.minute}) {g.type ? `[${g.type}]` : ''}
                  </span>
                ))}
              </div>
            )}
          </div>
        ))}
      </div>
    </div>
  );
};
