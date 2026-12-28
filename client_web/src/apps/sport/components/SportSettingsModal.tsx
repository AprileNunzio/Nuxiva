import React, { useState } from 'react';
import { Bell, Sliders, Volume2, X } from 'lucide-react';
import { useScopedI18n } from '../../../shared/i18n/useScopedI18n';
import { PersonPicker } from '../person/PersonPicker';
import { useSportPerson } from '../person/PersonContext';
import { SportCard } from '../types';

interface SportSettingsModalProps {
  readonly sportsList: readonly SportCard[];
  readonly onClose: () => void;
}

export const SportSettingsModal: React.FC<SportSettingsModalProps> = ({ sportsList, onClose }) => {
  const { t } = useScopedI18n('apps/sport');
  const { prefs, slug, update, saveState } = useSportPerson();
  const initialSport = prefs.default_sport || sportsList[0]?.id || '';
  const [draftSport, setDraftSport] = useState<string>(initialSport);
  const [draftTv, setDraftTv] = useState<string>(prefs.tv[initialSport] ?? '');
  const [draftVoice, setDraftVoice] = useState<boolean>(prefs.voice);
  const [draftGoals, setDraftGoals] = useState<boolean>(prefs.alerts.goals);

  const chooseSport = (sport: string) => {
    setDraftSport(sport);
    setDraftTv(prefs.tv[sport] ?? '');
  };

  const save = async () => {
    await update((current) => ({
      ...current,
      default_sport: draftSport,
      voice: draftVoice,
      alerts: { ...current.alerts, goals: draftGoals },
      tv: draftTv.trim() ? { ...current.tv, [draftSport]: draftTv.trim() } : current.tv,
    }));
    onClose();
  };

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-labelledby="sport-settings-title"
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/70 p-3 backdrop-blur-sm sm:p-4"
    >
      <div className="relative max-h-full w-full max-w-lg overflow-y-auto rounded-2xl border border-slate-200 bg-white p-4 shadow-2xl sm:p-6">
        <div className="flex items-center justify-between border-b border-slate-200 pb-3">
          <div className="flex items-center gap-2">
            <Sliders className="h-5 w-5 text-cyan-600" aria-hidden="true" />
            <h3 id="sport-settings-title" className="text-sm font-bold text-slate-900">
              {t('settings_title')}
            </h3>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t('settings_cancel')}
            className="rounded-lg p-1 text-slate-500 hover:text-slate-900"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="mt-4 flex flex-col gap-4 text-xs">
          <PersonPicker key={slug} />

          <div>
            <label htmlFor="sport-default" className="mb-1 block font-semibold text-slate-600">
              {t('settings_default_sport')}
            </label>
            <select
              id="sport-default"
              value={draftSport}
              onChange={(e) => chooseSport(e.target.value)}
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
            <label htmlFor="sport-tv" className="mb-1 block font-semibold text-slate-600">
              {t('settings_tv_channel')}
            </label>
            <input
              id="sport-tv"
              type="text"
              maxLength={60}
              value={draftTv}
              onChange={(e) => setDraftTv(e.target.value)}
              placeholder={t('settings_tv_placeholder')}
              className="w-full rounded-xl border border-slate-200 bg-slate-50 px-3 py-2 text-xs text-slate-900 focus:border-cyan-500 focus:outline-none"
            />
          </div>

          <div className="flex flex-col gap-2 border-t border-slate-200 pt-2">
            <label className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-slate-200 bg-slate-50/60 p-3">
              <div className="flex items-center gap-2.5">
                <Volume2 className="h-4 w-4 shrink-0 text-cyan-600" aria-hidden="true" />
                <div>
                  <span className="block font-semibold text-slate-900">{t('settings_voice')}</span>
                  <span className="text-[10px] text-slate-500">{t('settings_voice_hint')}</span>
                </div>
              </div>
              <input type="checkbox" checked={draftVoice} onChange={(e) => setDraftVoice(e.target.checked)} className="h-4 w-4 rounded accent-cyan-500" />
            </label>

            <label className="flex cursor-pointer items-center justify-between gap-3 rounded-xl border border-slate-200 bg-slate-50/60 p-3">
              <div className="flex items-center gap-2.5">
                <Bell className="h-4 w-4 shrink-0 text-amber-600" aria-hidden="true" />
                <div>
                  <span className="block font-semibold text-slate-900">{t('settings_goals')}</span>
                  <span className="text-[10px] text-slate-500">{t('settings_goals_hint')}</span>
                </div>
              </div>
              <input type="checkbox" checked={draftGoals} onChange={(e) => setDraftGoals(e.target.checked)} className="h-4 w-4 rounded accent-cyan-500" />
            </label>
          </div>
        </div>

        <div className="mt-5 flex flex-wrap items-center justify-end gap-2 border-t border-slate-200 pt-3">
          <button
            type="button"
            onClick={onClose}
            className="rounded-xl border border-slate-200 px-4 py-2 text-xs font-semibold text-slate-600 hover:bg-slate-100"
          >
            {t('settings_cancel')}
          </button>
          <button
            type="button"
            disabled={saveState === 'saving'}
            onClick={() => void save()}
            className="rounded-xl bg-gradient-to-r from-cyan-600 to-cyan-500 px-5 py-2 text-xs font-bold text-white shadow-md shadow-cyan-600/30 hover:brightness-110 disabled:opacity-60"
          >
            {t('settings_save')}
          </button>
        </div>
      </div>
    </div>
  );
};
