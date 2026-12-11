import React from 'react';
import { Tv } from 'lucide-react';
import { saveSportPrefs } from '../../api';
import { HockeyState } from './useHockeyModule';

export const HockeyTvStep: React.FC<{ readonly s: HockeyState }> = ({ s }) => {
  const { onOpenTvChannel, favoriteTeams, preferredTvChannel, setPreferredTvChannel } = s;
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Canali TV & IPTV per lo Streaming dell'Hockey</h3>
        <p className="text-xs text-slate-600">
          Sintonizzazione automatica immediata con l'applicazione IPTV di Nuxiva.
        </p>
      </div>

      <div className="grid grid-cols-1 cq-sm:grid-cols-2 cq-md:grid-cols-3 gap-3.5">
        {[
          { name: 'Sky Sport Arena', desc: 'Dirette esclusive NHL con telecronaca in italiano', icon: '📺' },
          { name: 'NHL.tv', desc: 'Tutte le oltre 1.300 partite della stagione regolare e Playoff', icon: '🏒' },
          { name: 'DAZN', desc: 'Partita della settimana NHL e Alps Hockey League', icon: '⚡' },
          { name: 'Eurosport 1 & 2', desc: 'Mondiali IIHF Top Division e Champions Hockey League', icon: '🌍' },
        ].map((ch) => (
          <div
            key={ch.name}
            className={`flex flex-col justify-between p-4 rounded-2xl border transition ${
              preferredTvChannel === ch.name
                ? 'border-cyan-500/80 bg-cyan-950/20 ring-1 ring-cyan-500/40'
                : 'border-slate-200 bg-white/80 hover:border-slate-300'
            }`}
          >
            <div>
              <div className="flex items-center gap-2 mb-2">
                <span className="text-2xl">{ch.icon}</span>
                <h4 className="text-xs font-bold text-slate-900">{ch.name}</h4>
              </div>
              <p className="text-[11px] text-slate-600">{ch.desc}</p>
            </div>

            <div className="mt-4 flex items-center gap-2">
              <button
                type="button"
                onClick={() => {
                  setPreferredTvChannel(ch.name);
                  void saveSportPrefs('household', {
                    default_sport: 'hockey',
                    favorite_teams: favoriteTeams,
                    preferred_tv_channel: ch.name,
                  });
                }}
                className={`flex-1 rounded-xl px-3 py-1.5 text-xs font-semibold border transition ${
                  preferredTvChannel === ch.name
                    ? 'bg-cyan-500/20 border-cyan-500/40 text-cyan-700'
                    : 'bg-slate-100 border-slate-300 text-slate-600 hover:text-slate-900'
                }`}
              >
                {preferredTvChannel === ch.name ? 'Canale Predefinito ✓' : 'Imposta Predefinito'}
              </button>

              <button
                type="button"
                onClick={() => {
                  if (onOpenTvChannel) onOpenTvChannel(ch.name);
                }}
                className="rounded-xl bg-cyan-600 hover:bg-cyan-500 px-3 py-1.5 text-xs font-bold text-white transition shadow-sm"
              >
                <Tv className="h-3.5 w-3.5" />
              </button>
            </div>
          </div>
        ))}
      </div>
    </div>
  );
};
