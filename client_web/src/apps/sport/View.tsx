import React, { useEffect, useState } from 'react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { OSAppLayout, OSSidebar, Empty } from '../shared/kit';
import { SportId } from './types';
import {
  Trophy,
  ArrowLeft,
  Search,
  Tv,
  ChevronRight,
  Sliders,
} from 'lucide-react';
import { fetchSportsOverview, saveSportPrefs, SportPreferences } from './api';

import { SPORTS } from './catalog';
import { SPORT_MODULES } from './sportModules';
import { SportSettingsModal } from './components/SportSettingsModal';

export const View: React.FC = () => {
  const { t } = useScopedI18n('apps/sport');

  const [selectedSport, setSelectedSport] = useState<SportId | null>(null);
  const [selectedCategory, setSelectedCategory] = useState<string>('all');
  const [searchQuery, setSearchQuery] = useState<string>('');

  const [showSettingsModal, setShowSettingsModal] = useState<boolean>(false);
  const [globalPrefs, setGlobalPrefs] = useState<SportPreferences>({
    default_sport: 'football',
    favorite_teams: ['Inter', 'Napoli', 'Juventus', 'Milan'],
    voice_alerts: true,
    notify_goals: true,
    preferred_tv_channel: 'Sky Sport Calcio HD',
  });
  const [saveStatus, setSaveStatus] = useState<string | null>(null);

  useEffect(() => {
    fetchSportsOverview()
      .then((res) => {
        const hPrefs = res?.prefs?.household;
        if (hPrefs) {
          setGlobalPrefs((prev) => ({ ...prev, ...hPrefs }));
          if (hPrefs.default_sport && !selectedSport) {
          }
        }
      })
      .catch(() => {});
  }, []);

  const handleSaveGlobalPrefs = async () => {
    setSaveStatus('Salvataggio...');
    try {
      await saveSportPrefs('household', globalPrefs);
      setSaveStatus('Preferenze salvate con successo!');
      setTimeout(() => {
        setSaveStatus(null);
        setShowSettingsModal(false);
      }, 1500);
    } catch {
      setSaveStatus('Errore durante il salvataggio');
      setTimeout(() => setSaveStatus(null), 3000);
    }
  };

  const sportsList = SPORTS;

  const categories = [
    { id: 'all', label: t('categories_all') },
    { id: 'team', label: t('categories_team') },
    { id: 'motors', label: t('categories_motors') },
    { id: 'racket', label: t('categories_racket') },
    { id: 'combat', label: t('categories_combat') },
    { id: 'individual', label: t('categories_individual') },
  ];

  const filteredSports = sportsList.filter((sp) => {
    if (selectedCategory !== 'all' && sp.category !== selectedCategory) return false;
    if (searchQuery.trim()) {
      const q = searchQuery.toLowerCase();
      const matchName = sp.defaultName.toLowerCase().includes(q);
      const matchLeagues = sp.popularLeagues.some((l) => l.toLowerCase().includes(q));
      return matchName || matchLeagues;
    }
    return true;
  });

  const handleOpenTvChannel = (channelName: string) => {
    alert(`Apertura automatica canale IPTV: ${channelName}`);
  };

  const renderActiveSportModule = () => {
    const Module = selectedSport ? SPORT_MODULES[selectedSport] : null;
    return Module ? <Module onOpenTvChannel={handleOpenTvChannel} /> : null;
  };

  const activeSportObj = sportsList.find((s) => s.id === selectedSport);

  const sidebarItems = [
    { id: 'overview', label: t('all_sports'), icon: <Trophy className="h-4 w-4" /> },
    ...sportsList.map((sp) => ({
      id: sp.id,
      label: sp.defaultName,
      count: sp.activeCompetitions,
    })),
  ];

  return (
    <div className="relative h-full w-full select-none overflow-hidden bg-slate-50 text-slate-900">
      <OSAppLayout
        sidebar={
          <OSSidebar
            title={t('title')}
            items={sidebarItems}
            activeId={selectedSport || 'overview'}
            onSelect={(id) => {
              if (id === 'overview') {
                setSelectedSport(null);
              } else {
                setSelectedSport(id as SportId);
              }
            }}
            footer={
              <div className="flex flex-col gap-2 p-2 border-t border-slate-200">
                <button
                  type="button"
                  onClick={() => setShowSettingsModal(true)}
                  className="flex w-full items-center justify-center gap-1.5 rounded-xl border border-slate-200 bg-white/90 hover:bg-slate-100 px-3 py-2 text-xs font-semibold text-slate-800 transition"
                >
                  <Sliders className="h-3.5 w-3.5 text-cyan-600" />
                  <span>Opzioni & Preferenze</span>
                </button>
                <div className="text-[10px] text-slate-500 text-center">
                  13 Discipline con Dirette TV
                </div>
              </div>
            }
          />
        }
        content={
          <div className="flex h-full flex-col overflow-hidden">
            {/* Topbar */}
            <div className="flex flex-wrap items-center justify-between gap-3 border-b border-slate-200 bg-slate-50/80 p-3.5 backdrop-blur-md">
              <div className="flex items-center gap-3">
                {selectedSport ? (
                  <button
                    type="button"
                    onClick={() => setSelectedSport(null)}
                    className="flex items-center gap-1.5 rounded-xl border border-slate-300 bg-slate-100 px-3.5 py-1.5 text-xs font-semibold text-slate-800 hover:bg-slate-200 transition"
                  >
                    <ArrowLeft className="h-3.5 w-3.5" />
                    <span>{t('back_to_sports')}</span>
                  </button>
                ) : (
                  <div className="flex items-center gap-2.5">
                    <div className="flex h-8 w-8 items-center justify-center rounded-xl bg-amber-500/10 border border-amber-500/20">
                      <Trophy className="h-4 w-4 text-amber-600" />
                    </div>
                    <div>
                      <h2 className="text-sm font-bold text-slate-900">{t('app_name')}</h2>
                      <span className="text-[11px] text-slate-500">Hub Sportivo con Dati Ufficiali e Canali TV</span>
                    </div>
                  </div>
                )}

                {selectedSport && activeSportObj && (
                  <div className="flex items-center gap-2">
                    <span className="text-xl">{activeSportObj.icon}</span>
                    <span className="text-sm font-bold text-slate-900">{activeSportObj.defaultName}</span>
                  </div>
                )}
              </div>

              <div className="flex items-center gap-2">
                {!selectedSport && (
                  <div className="relative w-64">
                    <Search className="absolute left-3 top-2.5 h-3.5 w-3.5 text-slate-500" />
                    <input
                      type="text"
                      value={searchQuery}
                      onChange={(e) => setSearchQuery(e.target.value)}
                      placeholder={t('search_sport')}
                      className="w-full rounded-xl border border-slate-200 bg-white/90 pl-8 pr-3 py-1.5 text-xs text-slate-900 placeholder-slate-400 focus:border-cyan-500 focus:outline-none"
                    />
                  </div>
                )}

                <button
                  type="button"
                  onClick={() => setShowSettingsModal(true)}
                  className="flex items-center gap-1.5 rounded-xl border border-slate-200 bg-white/90 px-3 py-1.5 text-xs font-semibold text-slate-600 hover:bg-slate-100 hover:text-slate-900 transition"
                  title="Preferenze e opzioni predefinite"
                >
                  <Sliders className="h-3.5 w-3.5 text-cyan-600" />
                  <span className="hidden sm:inline">Impostazioni</span>
                </button>
              </div>
            </div>

            {/* Area Contenuto */}
            <div className="flex-1 overflow-y-auto p-4 sm:p-5">
              {selectedSport ? (
                renderActiveSportModule()
              ) : (
                <div className="flex flex-col gap-5">
                  {/* Categorie filtri */}
                  <div className="flex flex-wrap items-center gap-2">
                    {categories.map((c) => (
                      <button
                        key={c.id}
                        type="button"
                        onClick={() => setSelectedCategory(c.id)}
                        className={`rounded-xl px-3.5 py-1.5 text-xs font-bold transition shadow-sm ${
                          selectedCategory === c.id
                            ? 'bg-gradient-to-r from-cyan-600 to-cyan-500 text-white shadow-cyan-500/20'
                            : 'border border-slate-200 bg-white/90 text-slate-600 hover:border-slate-300 hover:text-slate-900'
                        }`}
                      >
                        {c.label}
                      </button>
                    ))}
                  </div>

                  {/* CARDS GRIGLIA SPORT AD ALTO CONTRASTO E VISIBILITA' */}
                  {filteredSports.length === 0 ? (
                    <Empty>Nessuno sport trovato corrispondente alla ricerca.</Empty>
                  ) : (
                    <div className="grid grid-cols-1 gap-4 cq-sm:grid-cols-2 cq-lg:grid-cols-3 cq-xl:grid-cols-4">
                      {filteredSports.map((sp) => (
                        <div
                          key={sp.id}
                          onClick={() => setSelectedSport(sp.id)}
                          className={`group relative flex flex-col justify-between rounded-2xl border border-slate-200 bg-white/95 p-5 shadow-lg hover:border-cyan-500/70 hover:shadow-cyan-500/10 hover:shadow-2xl transition-all duration-200 cursor-pointer overflow-hidden`}
                        >
                          {/* Accent background soft glow */}
                          <div
                            className={`absolute -right-8 -top-8 h-28 w-28 rounded-full bg-gradient-to-br ${sp.gradient} opacity-20 blur-xl group-hover:opacity-40 transition`}
                          />

                          <div>
                            <div className="flex items-center justify-between">
                              <span className="text-4xl filter drop-shadow-md group-hover:scale-110 transition duration-200">
                                {sp.icon}
                              </span>

                              <span className="flex items-center gap-1.5 rounded-full bg-slate-100 border border-slate-300 px-3 py-1 text-[11px] font-bold text-cyan-700">
                                <Tv className="h-3 w-3 text-cyan-600" />
                                {sp.activeCompetitions} tornei
                              </span>
                            </div>

                            <h3 className="mt-4 text-base font-bold text-slate-900 group-hover:text-cyan-700 transition">
                              {sp.defaultName}
                            </h3>

                            <p className="text-xs text-slate-600 mt-1">
                              Scheda a step con classifiche, risultati in tempo reale e canali TV.
                            </p>

                            <div className="mt-3 flex flex-wrap gap-1.5">
                              {sp.popularLeagues.slice(0, 3).map((lg) => (
                                <span
                                  key={lg}
                                  className="rounded-lg bg-slate-100/90 px-2.5 py-1 text-[11px] font-medium text-slate-800 border border-slate-300/60"
                                >
                                  {lg}
                                </span>
                              ))}
                            </div>
                          </div>

                          <div className="mt-5 pt-3.5 border-t border-slate-200 flex items-center justify-between text-xs font-bold text-cyan-600 group-hover:text-cyan-700 transition">
                            <span>Apri Scheda Sport</span>
                            <ChevronRight className="h-4 w-4 transform group-hover:translate-x-1 transition" />
                          </div>
                        </div>
                      ))}
                    </div>
                  )}
                </div>
              )}
            </div>
          </div>
        }
      />

      {showSettingsModal && (
        <SportSettingsModal
            sportsList={sportsList}
            globalPrefs={globalPrefs}
            setGlobalPrefs={setGlobalPrefs}
            saveStatus={saveStatus}
            setShowSettingsModal={setShowSettingsModal}
            handleSaveGlobalPrefs={() => void handleSaveGlobalPrefs()}
          />
      )}
    </div>
  );
};

export default View;
