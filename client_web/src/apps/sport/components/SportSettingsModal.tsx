import React from 'react';
import { Bell, Sliders, Volume2, X } from 'lucide-react';
import { SportPreferences } from '../api';
import { SportCard } from '../types';

interface SportSettingsModalProps {
  readonly sportsList: readonly SportCard[];
  readonly globalPrefs: SportPreferences;
  readonly setGlobalPrefs: (prefs: SportPreferences) => void;
  readonly saveStatus: string | null;
  readonly setShowSettingsModal: (open: boolean) => void;
  readonly handleSaveGlobalPrefs: () => void;
}

export const SportSettingsModal: React.FC<SportSettingsModalProps> = ({
  sportsList,
  globalPrefs,
  setGlobalPrefs,
  saveStatus,
  setShowSettingsModal,
  handleSaveGlobalPrefs,
}) => (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 backdrop-blur-sm p-4">
      <div className="relative w-full max-w-lg rounded-2xl border border-slate-200 bg-white p-6 shadow-2xl">
        <div className="flex items-center justify-between border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <Sliders className="h-5 w-5 text-cyan-600" />
            <h3 className="text-sm font-bold text-slate-900">Preferenze e Opzioni Sport</h3>
          </div>
          <button
            type="button"
            onClick={() => setShowSettingsModal(false)}
            className="rounded-lg p-1 text-slate-500 hover:text-slate-900"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 flex flex-col gap-4 text-xs">
          <div>
            <label className="block text-slate-600 font-semibold mb-1">Sport Predefinito</label>
            <select
              value={globalPrefs.default_sport}
              onChange={(e) => setGlobalPrefs({ ...globalPrefs, default_sport: e.target.value })}
              className="w-full rounded-xl border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            >
              {sportsList.map((s) => (
                <option key={s.id} value={s.id}>
                  {s.icon} {s.defaultName}
                </option>
              ))}
            </select>
          </div>

          <div>
            <label className="block text-slate-600 font-semibold mb-1">Canale TV Predefinito per lo Sport</label>
            <input
              type="text"
              value={globalPrefs.preferred_tv_channel || ''}
              onChange={(e) => setGlobalPrefs({ ...globalPrefs, preferred_tv_channel: e.target.value })}
              placeholder="Es. Sky Sport Calcio HD o DAZN 1 HD"
              className="w-full rounded-xl border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            />
          </div>

          <div className="flex flex-col gap-2 pt-2 border-t border-slate-200">
            <label className="flex items-center justify-between p-3 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer">
              <div className="flex items-center gap-2.5">
                <Volume2 className="h-4 w-4 text-cyan-600" />
                <div>
                  <span className="font-semibold text-slate-900 block">Annunci Vocali dell'Assistente</span>
                  <span className="text-[10px] text-slate-500">Avvisa vocalmente in casa per inizio gare e gol</span>
                </div>
              </div>
              <input
                type="checkbox"
                checked={globalPrefs.voice_alerts}
                onChange={(e) => setGlobalPrefs({ ...globalPrefs, voice_alerts: e.target.checked })}
                className="h-4 w-4 rounded accent-cyan-500"
              />
            </label>

            <label className="flex items-center justify-between p-3 rounded-xl border border-slate-200 bg-slate-50/60 cursor-pointer">
              <div className="flex items-center gap-2.5">
                <Bell className="h-4 w-4 text-amber-600" />
                <div>
                  <span className="font-semibold text-slate-900 block">Notifiche Popup Gol in Diretta</span>
                  <span className="text-[10px] text-slate-500">Mostra un banner in tempo reale quando c'è un gol</span>
                </div>
              </div>
              <input
                type="checkbox"
                checked={globalPrefs.notify_goals}
                onChange={(e) => setGlobalPrefs({ ...globalPrefs, notify_goals: e.target.checked })}
                className="h-4 w-4 rounded accent-cyan-500"
              />
            </label>
          </div>

          {saveStatus && (
            <div className="rounded-xl bg-cyan-950/50 border border-cyan-500/30 p-2 text-center text-xs text-cyan-700">
              {saveStatus}
            </div>
          )}
        </div>

        <div className="mt-5 flex items-center justify-end gap-2 border-t border-slate-200 pt-3">
          <button
            type="button"
            onClick={() => setShowSettingsModal(false)}
            className="rounded-xl border border-slate-200 px-4 py-2 text-xs font-semibold text-slate-600 hover:bg-slate-100"
          >
            Annulla
          </button>
          <button
            type="button"
            onClick={handleSaveGlobalPrefs}
            className="rounded-xl bg-gradient-to-r from-cyan-600 to-cyan-500 px-5 py-2 text-xs font-bold text-white shadow-md shadow-cyan-600/30 hover:brightness-110"
          >
            Salva Impostazioni
          </button>
        </div>
      </div>
    </div>
);
