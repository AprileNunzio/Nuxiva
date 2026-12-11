import React from 'react';
import { Star } from 'lucide-react';
import { HockeyState } from './useHockeyModule';

export const HockeyStandingsStep: React.FC<{ readonly s: HockeyState }> = ({ s }) => {
  const { selectedDivision, setSelectedDivision, favoriteTeams, filteredStandings } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3 rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <div>
          <h3 className="text-sm font-bold text-slate-900">Classifica Ufficiale NHL per Division (32 Squadre)</h3>
          <p className="text-xs text-slate-600 mt-0.5">Punti: 2 per vittoria (W), 1 per sconfitta OT (OTL), 0 per sconfitta (L)</p>
        </div>

        <div className="flex flex-wrap items-center gap-1.5 rounded-xl border border-slate-200 bg-slate-50 p-1">
          {['Atlantic', 'Metropolitan', 'Central', 'Pacific'].map((div) => (
            <button
              key={div}
              type="button"
              onClick={() => setSelectedDivision(div)}
              className={`rounded-lg px-3 py-1 text-xs font-bold transition ${
                selectedDivision === div
                  ? 'bg-cyan-600 text-white shadow-sm'
                  : 'text-slate-500 hover:text-slate-800'
              }`}
            >
              {div}
            </button>
          ))}
        </div>
      </div>

      <div className="overflow-x-auto rounded-2xl border border-slate-200 bg-white/80 shadow-md">
        <table className="w-full text-left text-xs">
          <thead className="bg-slate-50/90 text-[11px] font-bold uppercase text-slate-500 border-b border-slate-200">
            <tr>
              <th className="py-3 px-3.5">#</th>
              <th className="py-3 px-3.5">Franchigia</th>
              <th className="py-3 px-2.5 text-center">GP</th>
              <th className="py-3 px-2.5 text-center">W</th>
              <th className="py-3 px-2.5 text-center">L</th>
              <th className="py-3 px-2.5 text-center">OTL</th>
              <th className="py-3 px-2.5 text-center">GF</th>
              <th className="py-3 px-2.5 text-center">GA</th>
              <th className="py-3 px-2.5 text-center">DIFF</th>
              <th className="py-3 px-3.5 text-right">Punti</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-200/60 font-mono">
            {filteredStandings.map((s, idx) => {
              const isPlayoff = idx < 3;
              return (
                <tr
                  key={s.abbr}
                  className={`hover:bg-slate-800/40 transition ${
                    isPlayoff ? 'bg-cyan-950/15' : ''
                  }`}
                >
                  <td className="py-3 px-3.5 font-bold">
                    <span
                      className={`inline-block w-5 text-center rounded text-[11px] ${
                        isPlayoff ? 'bg-cyan-500/20 text-cyan-700 font-extrabold' : 'text-slate-500'
                      }`}
                    >
                      {s.rank}
                    </span>
                  </td>
                  <td className="py-3 px-3.5 font-sans font-semibold text-slate-900 flex items-center gap-2">
                    <span className="font-bold text-cyan-700 font-mono text-[11px]">{s.abbr}</span>
                    <span>{s.name}</span>
                    {favoriteTeams.includes(s.name) && (
                      <Star className="h-3.5 w-3.5 fill-amber-400 text-amber-600" />
                    )}
                  </td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.gp}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.w}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.l}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.otl}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.gf}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">{s.ga}</td>
                  <td className="py-3 px-2.5 text-center text-slate-600">
                    {s.diff > 0 ? `+${s.diff}` : s.diff}
                  </td>
                  <td className="py-3 px-3.5 text-right font-bold text-cyan-700 text-sm">
                    {s.pts}
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
