import React from 'react';
import { Star, RefreshCw } from 'lucide-react';
import { FootballState } from './useFootballModule';

export const FootballStandingsStep: React.FC<{ readonly s: FootballState }> = ({ s }) => {
  const { selectedLeague, favoriteTeams, teams, standings, isLoading, loadLeagueData, activeLeagueObj } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center justify-between rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <div>
          <div className="flex items-center gap-2">
            <span className="text-xl">{activeLeagueObj.flag}</span>
            <h3 className="text-sm font-bold text-slate-900">{activeLeagueObj.name} - Classifica Ufficiale Completa</h3>
          </div>
          <p className="text-xs text-slate-600 mt-0.5">Tutte le 20 squadre con statistiche ufficiali</p>
        </div>
        <button
          type="button"
          onClick={() => void loadLeagueData(selectedLeague)}
          disabled={isLoading}
          className="flex items-center gap-1.5 rounded-xl border border-slate-300 bg-slate-100 px-3 py-1.5 text-xs font-semibold text-slate-800 hover:bg-slate-200 transition disabled:opacity-50"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${isLoading ? 'animate-spin text-cyan-600' : ''}`} />
          <span>Ricarica</span>
        </button>
      </div>

      <div className="overflow-x-auto rounded-2xl border border-slate-200 bg-white/80 shadow-md">
        <table className="w-full text-left text-xs">
          <thead className="bg-slate-50/90 text-[11px] font-bold uppercase text-slate-500 border-b border-slate-200">
            <tr>
              <th className="py-3 px-3.5">#</th>
              <th className="py-3 px-3.5">Squadra</th>
              <th className="py-3 px-3 text-center">G</th>
              <th className="py-3 px-3 text-center">V</th>
              <th className="py-3 px-3 text-center">N</th>
              <th className="py-3 px-3 text-center">P</th>
              <th className="py-3 px-3 text-center">Diff</th>
              <th className="py-3 px-3.5 text-right">Punti</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-200/60 font-mono">
            {standings.length > 0
              ? standings.map((s, idx) => {
                  const rank = s.rank || idx + 1;
                  const isUcl = rank <= 4;
                  const isRelegation = rank >= 18;
                  return (
                    <tr
                      key={s.id || s.name}
                      className={`hover:bg-slate-800/40 transition ${
                        isUcl ? 'bg-cyan-950/10' : isRelegation ? 'bg-rose-950/10' : ''
                      }`}
                    >
                      <td className="py-3 px-3.5 font-bold">
                        <span
                          className={`inline-block w-5 text-center rounded text-[11px] ${
                            isUcl
                              ? 'bg-cyan-500/20 text-cyan-700 font-extrabold'
                              : isRelegation
                              ? 'bg-rose-500/20 text-rose-700'
                              : 'text-slate-500'
                          }`}
                        >
                          {rank}
                        </span>
                      </td>
                      <td className="py-3 px-3.5 font-sans font-semibold text-slate-900 flex items-center gap-2">
                        <span>{s.name}</span>
                        {favoriteTeams.includes(s.name) && (
                          <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                        )}
                      </td>
                      <td className="py-3 px-3 text-center text-slate-600">{s.played}</td>
                      <td className="py-3 px-3 text-center text-slate-600">{s.won}</td>
                      <td className="py-3 px-3 text-center text-slate-600">{s.drawn}</td>
                      <td className="py-3 px-3 text-center text-slate-600">{s.lost}</td>
                      <td className="py-3 px-3 text-center text-slate-500">
                        {s.diff > 0 ? `+${s.diff}` : s.diff}
                      </td>
                      <td className="py-3 px-3.5 text-right font-bold text-cyan-700 text-sm">
                        {s.points}
                      </td>
                    </tr>
                  );
                })
              : teams.map((team, idx) => (
                  <tr key={team.id || team.name} className="hover:bg-slate-100/40 transition">
                    <td className="py-2.5 px-3.5 font-bold text-slate-500">{idx + 1}</td>
                    <td className="py-2.5 px-3.5 font-sans font-semibold text-slate-900 flex items-center gap-2">
                      <span>{team.name}</span>
                      {favoriteTeams.includes(team.name) && (
                        <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                      )}
                    </td>
                    <td className="py-2.5 px-3 text-center text-slate-500">-</td>
                    <td className="py-2.5 px-3 text-center text-slate-500">-</td>
                    <td className="py-2.5 px-3 text-center text-slate-500">-</td>
                    <td className="py-2.5 px-3 text-center text-slate-500">-</td>
                    <td className="py-2.5 px-3 text-center text-slate-500">-</td>
                    <td className="py-2.5 px-3.5 text-right font-bold text-cyan-700">-</td>
                  </tr>
                ))}
          </tbody>
        </table>
      </div>
    </div>
  );
};
