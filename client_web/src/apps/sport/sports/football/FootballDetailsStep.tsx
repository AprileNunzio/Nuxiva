import React from 'react';
import { Star } from 'lucide-react';
import { FootballState } from './useFootballModule';

export const FootballDetailsStep: React.FC<{ readonly s: FootballState }> = ({ s }) => {
  const { favoriteTeams, teams, toggleFavorite } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Dettagli & Approfondimenti Squadre</h3>
        <p className="text-xs text-slate-600">
          Visualizza tutte le 20 squadre iscritte con abbreviazioni, colori ufficiali e preferenze salvate.
        </p>
      </div>

      <div className="grid grid-cols-1 cq-sm:grid-cols-2 cq-lg:grid-cols-3 gap-3">
        {teams.map((t) => {
          const isFav = favoriteTeams.includes(t.name);
          return (
            <div
              key={t.id || t.name}
              className="flex items-center justify-between p-3.5 rounded-2xl border border-slate-200 bg-white/80 hover:border-slate-300 transition"
            >
              <div className="flex items-center gap-3">
                <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-slate-100 border border-slate-300 font-mono font-bold text-cyan-700 text-xs">
                  {t.abbr || t.name.slice(0, 3).toUpperCase()}
                </div>
                <div>
                  <h4 className="text-xs font-bold text-slate-900">{t.name}</h4>
                  <span className="text-[11px] text-slate-500">{t.short || t.name}</span>
                </div>
              </div>
              <button
                type="button"
                onClick={() => toggleFavorite(t.name)}
                className={`rounded-xl p-2 transition ${
                  isFav ? 'text-amber-600 bg-amber-500/10' : 'text-slate-500 hover:text-slate-900 hover:bg-slate-100'
                }`}
              >
                <Star className={`h-4 w-4 ${isFav ? 'fill-amber-400' : ''}`} />
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
};
