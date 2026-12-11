import React from 'react';
import { Star, Bell, Volume2 } from 'lucide-react';
import { saveSportPrefs } from '../../api';
import { FootballState } from './useFootballModule';

export const FootballFavoritesStep: React.FC<{ readonly s: FootballState }> = ({ s }) => {
  const { favoriteTeams, voiceAlerts, setVoiceAlerts, notifyGoals, setNotifyGoals, preferredTvChannel, teams, toggleFavorite } = s;
  return (
    <div className="flex flex-col gap-4 max-w-3xl">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Opzioni, Preferenze e Notifiche</h3>
        <p className="text-xs text-slate-600">
          Personalizza le squadre del cuore, gli annunci vocali e il canale preferito. Tutte le scelte sono salvate stabilmente su Nuxiva.
        </p>
      </div>

      <div className="rounded-2xl border border-slate-200 bg-white/80 p-5 flex flex-col gap-4">
        <h4 className="text-xs font-bold text-slate-900">Opzioni di Sistema e Notifiche Vocali</h4>
        <div className="grid grid-cols-1 cq-sm:grid-cols-2 gap-3">
          <label className="flex items-center justify-between p-3.5 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer">
            <div className="flex items-center gap-3">
              <Volume2 className="h-5 w-5 text-cyan-600" />
              <div>
                <span className="text-xs font-bold text-slate-900 block">Annunci Vocali Risultati</span>
                <span className="text-[10px] text-slate-500">Notifica vocale in casa all'inizio della gara</span>
              </div>
            </div>
            <input
              type="checkbox"
              checked={voiceAlerts}
              onChange={(e) => {
                setVoiceAlerts(e.target.checked);
                void saveSportPrefs('household', {
                  default_sport: 'football',
                  favorite_teams: favoriteTeams,
                  voice_alerts: e.target.checked,
                  notify_goals: notifyGoals,
                  preferred_tv_channel: preferredTvChannel,
                });
              }}
              className="h-4 w-4 rounded accent-cyan-500"
            />
          </label>

          <label className="flex items-center justify-between p-3.5 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer">
            <div className="flex items-center gap-3">
              <Bell className="h-5 w-5 text-amber-600" />
              <div>
                <span className="text-xs font-bold text-slate-900 block">Notifiche Gol in Tempo Reale</span>
                <span className="text-[10px] text-slate-500">Avviso a comparsa quando segna la tua squadra</span>
              </div>
            </div>
            <input
              type="checkbox"
              checked={notifyGoals}
              onChange={(e) => {
                setNotifyGoals(e.target.checked);
                void saveSportPrefs('household', {
                  default_sport: 'football',
                  favorite_teams: favoriteTeams,
                  voice_alerts: voiceAlerts,
                  notify_goals: e.target.checked,
                  preferred_tv_channel: preferredTvChannel,
                });
              }}
              className="h-4 w-4 rounded accent-cyan-500"
            />
          </label>
        </div>
      </div>

      <div className="rounded-2xl border border-slate-200 bg-white/80 p-5">
        <h4 className="text-xs font-bold text-slate-900 mb-3">Tutte le 20 Squadre della Serie A</h4>
        <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 gap-2.5">
          {teams.map((team) => {
            const isFav = favoriteTeams.includes(team.name);
            return (
              <button
                key={team.id || team.name}
                type="button"
                onClick={() => toggleFavorite(team.name)}
                className={`flex items-center justify-between p-3 rounded-xl border text-xs font-semibold transition ${
                  isFav
                    ? 'border-amber-500/60 bg-gradient-to-r from-amber-500/20 to-slate-50 text-amber-800 shadow-sm'
                    : 'border-slate-200 bg-slate-50/70 text-slate-600 hover:border-slate-300 hover:text-slate-900'
                }`}
              >
                <span>{team.name}</span>
                <Star className={`h-4 w-4 ${isFav ? 'fill-amber-400 text-amber-600' : 'text-slate-600'}`} />
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
};
