import React from 'react';
import {
  Star,
  Tv,
  Calendar,
  RefreshCw,
} from 'lucide-react';
import { FootballState } from './useFootballModule';

export const FootballScheduleStep: React.FC<{ readonly s: FootballState }> = ({ s }) => {
  const { onOpenTvChannel, selectedLeague, favoriteTeams, preferredTvChannel, matches, isLoading, loadLeagueData, activeLeagueObj } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <div>
          <div className="flex items-center gap-2">
            <span className="text-xl">{activeLeagueObj.flag}</span>
            <h3 className="text-sm font-bold text-slate-900">{activeLeagueObj.name} - Partite & Calendario Reale</h3>
          </div>
          <p className="text-xs text-slate-600 mt-0.5">Dati in diretta e risultati ufficiali</p>
        </div>
        <button
          type="button"
          onClick={() => void loadLeagueData(selectedLeague)}
          disabled={isLoading}
          className="flex items-center gap-1.5 rounded-xl border border-slate-300 bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-800 hover:bg-slate-200 transition disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${isLoading ? 'animate-spin text-cyan-600' : ''}`} />
          <span>Aggiorna</span>
        </button>
      </div>

      {isLoading ? (
        <div className="flex flex-col items-center justify-center p-12 text-slate-500">
          <RefreshCw className="h-8 w-8 animate-spin text-cyan-600 mb-2" />
          <span className="text-xs font-semibold">Caricamento partite ufficiali...</span>
        </div>
      ) : matches.length === 0 ? (
        <div className="flex flex-col items-center justify-center p-8 rounded-2xl border border-slate-200 bg-white/40 text-center">
          <Calendar className="h-10 w-10 text-slate-600 mb-2" />
          <h4 className="text-sm font-bold text-slate-900 mb-1">Nessuna partita programmata oggi</h4>
          <p className="text-xs text-slate-500 max-w-md">
            Non ci sono incontri in corso per questa giornata. Consulta la classifica o seleziona un altro campionato.
          </p>
        </div>
      ) : (
        <div className="flex flex-col gap-3">
          {matches.map((m) => (
            <div
              key={m.id}
              className="flex flex-col sm:flex-row sm:items-center justify-between gap-4 p-4 rounded-2xl border border-slate-200 bg-white/80 hover:border-slate-300 transition"
            >
              <div className="flex items-center gap-4 flex-1">
                <div className="flex flex-col items-center min-w-[70px]">
                  <span
                    className={`text-xs font-bold px-2.5 py-1 rounded-lg ${
                      m.state === 'in'
                        ? 'bg-emerald-500/20 text-emerald-700 border border-emerald-500/40 animate-pulse'
                        : m.state === 'post'
                        ? 'bg-slate-100 text-slate-600'
                        : 'bg-cyan-500/20 text-cyan-700'
                    }`}
                  >
                    {m.clock || (m.state === 'post' ? 'Finale' : 'In attesa')}
                  </span>
                  {m.venue && <span className="text-[10px] text-slate-500 mt-1 truncate">{m.venue}</span>}
                </div>

                <div className="flex-1">
                  <div className="flex items-center justify-between max-w-sm">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-bold text-slate-900">{m.home.name}</span>
                      {favoriteTeams.includes(m.home.name) && (
                        <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                      )}
                    </div>
                    <span className="text-base font-black font-mono text-cyan-700">
                      {m.home.score !== null && m.home.score !== undefined ? m.home.score : '-'}
                    </span>
                  </div>

                  <div className="flex items-center justify-between max-w-sm mt-1">
                    <div className="flex items-center gap-2">
                      <span className="text-sm font-bold text-slate-900">{m.away.name}</span>
                      {favoriteTeams.includes(m.away.name) && (
                        <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                      )}
                    </div>
                    <span className="text-base font-black font-mono text-cyan-700">
                      {m.away.score !== null && m.away.score !== undefined ? m.away.score : '-'}
                    </span>
                  </div>

                  {m.events && m.events.length > 0 && (
                    <p className="text-[11px] text-slate-600 mt-2 truncate">
                      ⚽ {m.events.map((e) => `${e.player} (${e.minute})`).join(' · ')}
                    </p>
                  )}
                </div>
              </div>

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => {
                    if (onOpenTvChannel) onOpenTvChannel(preferredTvChannel);
                  }}
                  className="flex items-center gap-1.5 rounded-xl bg-cyan-600 px-3.5 py-2 text-xs font-bold text-white hover:bg-cyan-500 transition shadow-md shadow-cyan-600/20"
                >
                  <Tv className="h-3.5 w-3.5" />
                  <span>Guarda Diretta TV</span>
                </button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
