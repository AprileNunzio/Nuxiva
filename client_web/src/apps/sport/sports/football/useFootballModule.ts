import { useEffect, useState, useCallback } from 'react';
import { SportStep } from '../../types';
import {
  fetchStandings,
  fetchTeams,
  fetchScoreboard,
  saveSportPrefs,
  fetchSportsOverview,
  SportTeam,
  StandingRow,
  ScoreboardMatch,
} from '../../api';
import { FootballModuleProps, SERIE_A_TEAMS_FALLBACK } from './model';

export function useFootballModule({ onOpenTvChannel }: FootballModuleProps) {
  const [currentStep, setCurrentStep] = useState<SportStep>('competition');
  const [selectedLeague, setSelectedLeague] = useState<string>('ita.1');
  const [favoriteTeams, setFavoriteTeams] = useState<string[]>(['Inter', 'Napoli', 'Juventus', 'Milan']);
  const [voiceAlerts, setVoiceAlerts] = useState<boolean>(true);
  const [notifyGoals, setNotifyGoals] = useState<boolean>(true);
  const [preferredTvChannel, setPreferredTvChannel] = useState<string>('Sky Sport Calcio HD');

  const [teams, setTeams] = useState<SportTeam[]>(SERIE_A_TEAMS_FALLBACK);
  const [standings, setStandings] = useState<StandingRow[]>([]);
  const [matches, setMatches] = useState<ScoreboardMatch[]>([]);
  const [isLoading, setIsLoading] = useState<boolean>(false);
  const [isSaving, setIsSaving] = useState<boolean>(false);
  const [saveSuccess, setSaveSuccess] = useState<boolean>(false);

  const leagues = [
    { code: 'ita.1', name: 'Serie A', flag: '🇮🇹', count: 20 },
    { code: 'ita.2', name: 'Serie B', flag: '🇮🇹', count: 20 },
    { code: 'ita.coppa_italia', name: 'Coppa Italia', flag: '🇮🇹', count: 16 },
    { code: 'uefa.champions', name: 'UEFA Champions League', flag: '🇪🇺', count: 36 },
    { code: 'uefa.europa', name: 'UEFA Europa League', flag: '🇪🇺', count: 36 },
    { code: 'uefa.europa.conf', name: 'UEFA Conference League', flag: '🇪🇺', count: 36 },
    { code: 'eng.1', name: 'Premier League', flag: '🏴󠁧󠁢󠁥󠁮󠁧󠁿', count: 20 },
    { code: 'esp.1', name: 'LaLiga', flag: '🇪🇸', count: 20 },
    { code: 'ger.1', name: 'Bundesliga', flag: '🇩🇪', count: 18 },
    { code: 'fra.1', name: 'Ligue 1', flag: '🇫🇷', count: 18 },
  ];

  useEffect(() => {
    fetchSportsOverview()
      .then((res) => {
        const hPrefs = res?.prefs?.household;
        if (hPrefs) {
          if (Array.isArray(hPrefs.favorite_teams) && hPrefs.favorite_teams.length > 0) {
            setFavoriteTeams(hPrefs.favorite_teams);
          }
          if (typeof hPrefs.voice_alerts === 'boolean') setVoiceAlerts(hPrefs.voice_alerts);
          if (typeof hPrefs.notify_goals === 'boolean') setNotifyGoals(hPrefs.notify_goals);
          if (hPrefs.preferred_tv_channel) setPreferredTvChannel(hPrefs.preferred_tv_channel);
        }
      })
      .catch(() => {});
  }, []);

  const loadLeagueData = useCallback(async (leagueCode: string) => {
    setIsLoading(true);
    try {
      const [tRes, sRes, mRes] = await Promise.allSettled([
        fetchTeams(leagueCode),
        fetchStandings(leagueCode),
        fetchScoreboard(leagueCode),
      ]);

      if (tRes.status === 'fulfilled' && tRes.value?.teams?.length > 0) {
        setTeams(tRes.value.teams);
      } else if (leagueCode === 'ita.1') {
        setTeams(SERIE_A_TEAMS_FALLBACK);
      }

      if (sRes.status === 'fulfilled' && sRes.value?.standings?.length > 0) {
        setStandings(sRes.value.standings);
      } else {
        setStandings([]);
      }

      if (mRes.status === 'fulfilled' && mRes.value?.events) {
        setMatches(mRes.value.events);
      } else {
        setMatches([]);
      }
    } catch {
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadLeagueData(selectedLeague);
  }, [selectedLeague, loadLeagueData]);

  const handleSavePreferences = async (newFavs: string[]) => {
    setIsSaving(true);
    setSaveSuccess(false);
    try {
      await saveSportPrefs('household', {
        default_sport: 'football',
        favorite_teams: newFavs,
        voice_alerts: voiceAlerts,
        notify_goals: notifyGoals,
        preferred_tv_channel: preferredTvChannel,
        leagues: [selectedLeague],
      });
      setSaveSuccess(true);
      setTimeout(() => setSaveSuccess(false), 3000);
    } catch (err) {
      console.error('Errore salvataggio preferenze sport:', err);
    } finally {
      setIsSaving(false);
    }
  };

  const toggleFavorite = (teamName: string) => {
    const updated = favoriteTeams.includes(teamName)
      ? favoriteTeams.filter((t) => t !== teamName)
      : [...favoriteTeams, teamName];
    setFavoriteTeams(updated);
    void handleSavePreferences(updated);
  };

  const activeLeagueObj = leagues.find((l) => l.code === selectedLeague) || leagues[0];

  return {
    onOpenTvChannel,
    currentStep,
    setCurrentStep,
    selectedLeague,
    setSelectedLeague,
    favoriteTeams,
    setFavoriteTeams,
    voiceAlerts,
    setVoiceAlerts,
    notifyGoals,
    setNotifyGoals,
    preferredTvChannel,
    setPreferredTvChannel,
    teams,
    setTeams,
    standings,
    setStandings,
    matches,
    setMatches,
    isLoading,
    setIsLoading,
    isSaving,
    setIsSaving,
    saveSuccess,
    setSaveSuccess,
    leagues,
    loadLeagueData,
    handleSavePreferences,
    toggleFavorite,
    activeLeagueObj,
  };
}

export type FootballState = ReturnType<typeof useFootballModule>;
