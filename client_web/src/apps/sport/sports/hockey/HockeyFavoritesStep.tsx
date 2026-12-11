import React from 'react';
import { Star, Bell, Volume2 } from 'lucide-react';
import { saveSportPrefs } from '../../api';
import { HockeyState } from './useHockeyModule';

export const HockeyFavoritesStep: React.FC<{ readonly s: HockeyState }> = ({ s }) => {
  const { favoriteTeams, voiceAlerts, setVoiceAlerts, goalHornAlerts, setGoalHornAlerts, preferredTvChannel, toggleFavorite } = s;
  return (
    <div className="flex flex-col gap-4 max-w-3xl">
      <div className="rounded-2xl border border-slate-200 bg-white/90 p-4 shadow-sm">
        <h3 className="text-sm font-bold text-slate-900 mb-1">Squadre del Cuore & Avvisi Vocali Hockey</h3>
        <p className="text-xs text-slate-600">
          Seleziona le franchigie NHL e squadre che vuoi seguire: Nuxiva ti avvisa a voce e con widget sul desktop quando c'è un gol o inizia una frazione.
        </p>
      </div>

      <div className="rounded-2xl border border-slate-200 bg-white/80 p-5 flex flex-col gap-4">
        <h4 className="text-xs font-bold text-slate-900">Opzioni Vocali e Notifiche</h4>
        <div className="grid grid-cols-1 cq-sm:grid-cols-2 gap-3">
          <label className="flex items-center justify-between p-3.5 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer">
            <div className="flex items-center gap-3">
              <Volume2 className="h-5 w-5 text-cyan-600" />
              <div>
                <span className="text-xs font-bold text-slate-900 block">Sirena Gol & Annuncio Vocale</span>
                <span className="text-[10px] text-slate-500">Riproduce il suono della sirena e annuncia il gol</span>
              </div>
            </div>
            <input
              type="checkbox"
              checked={goalHornAlerts}
              onChange={(e) => {
                setGoalHornAlerts(e.target.checked);
                void saveSportPrefs('household', {
                  default_sport: 'hockey',
                  favorite_teams: favoriteTeams,
                  voice_alerts: voiceAlerts,
                  notify_goals: e.target.checked,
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
                <span className="text-xs font-bold text-slate-900 block">Avviso Overtime e Rigori</span>
                <span className="text-[10px] text-slate-500">Notifica se la partita prosegue ai supplementari</span>
              </div>
            </div>
            <input
              type="checkbox"
              checked={voiceAlerts}
              onChange={(e) => {
                setVoiceAlerts(e.target.checked);
                void saveSportPrefs('household', {
                  default_sport: 'hockey',
                  favorite_teams: favoriteTeams,
                  voice_alerts: e.target.checked,
                  notify_goals: goalHornAlerts,
                  preferred_tv_channel: preferredTvChannel,
                });
              }}
              className="h-4 w-4 rounded accent-cyan-500"
            />
          </label>
        </div>
      </div>

      <div className="rounded-2xl border border-slate-200 bg-white/80 p-5">
        <h4 className="text-xs font-bold text-slate-900 mb-3">Franchigie NHL & Squadre Selezionabili</h4>
        <div className="grid grid-cols-2 cq-sm:grid-cols-3 cq-md:grid-cols-4 gap-2.5">
          {[
            'New York Rangers',
            'Boston Bruins',
            'Florida Panthers',
            'Toronto Maple Leafs',
            'Edmonton Oilers',
            'Colorado Avalanche',
            'Vegas Golden Knights',
            'Dallas Stars',
            'Winnipeg Jets',
            'Carolina Hurricanes',
            'Tampa Bay Lightning',
            'HC Bolzano',
            'HC Asiago',
            'SG Cortina',
            'Ritten Sport',
            'HC Pustertal',
          ].map((team) => {
            const isFav = favoriteTeams.includes(team);
            return (
              <button
                key={team}
                type="button"
                onClick={() => toggleFavorite(team)}
                className={`flex items-center justify-between p-3 rounded-xl border text-xs font-semibold transition ${
                  isFav
                    ? 'border-amber-500/60 bg-gradient-to-r from-amber-500/20 to-slate-50 text-amber-800 shadow-sm'
                    : 'border-slate-200 bg-slate-50/70 text-slate-600 hover:border-slate-300 hover:text-slate-900'
                }`}
              >
                <span>{team}</span>
                <Star className={`h-4 w-4 ${isFav ? 'fill-amber-400 text-amber-600' : 'text-slate-600'}`} />
              </button>
            );
          })}
        </div>
      </div>
    </div>
  );
};
