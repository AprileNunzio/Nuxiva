import { useEffect, useState, useCallback } from 'react';
import { reportError } from '../../../../shared/errors/errorBus';
import { SportStep } from '../../types';
import { fetchStandings, fetchTeams, fetchScoreboard, SportTeam, StandingRow, ScoreboardMatch } from '../../api';
import { useSportPerson } from '../../person/PersonContext';
import { usePersonPicks } from '../../person/usePersonPicks';
import { FootballModuleProps, MAX_FAVORITE_TEAMS } from './model';

export function useFootballModule({ onOpenTvChannel }: FootballModuleProps) {
  const { prefs, update } = useSportPerson();
  const { tvChannel, setTvChannel, voice, setVoice, goalAlerts, setGoalAlerts } = usePersonPicks('football');
  const [currentStep, setCurrentStep] = useState<SportStep>('competition');
  const [selectedLeague, setSelectedLeague] = useState<string>('ita.1');
  const [teams, setTeams] = useState<SportTeam[]>([]);
  const [standings, setStandings] = useState<StandingRow[]>([]);
  const [matches, setMatches] = useState<ScoreboardMatch[]>([]);
  const [isLoading, setIsLoading] = useState<boolean>(false);

  const favoriteTeams = prefs.teams.map((t) => t.name);
  const isFavorite = (team: { id: string }) =>
    prefs.teams.some((t) => t.league === selectedLeague && t.id === String(team.id));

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

  const loadLeagueData = useCallback(async (leagueCode: string) => {
    setIsLoading(true);
    try {
      const [tRes, sRes, mRes] = await Promise.allSettled([
        fetchTeams(leagueCode),
        fetchStandings(leagueCode),
        fetchScoreboard(leagueCode),
      ]);

      if (tRes.status === 'fulfilled') {
        setTeams(tRes.value?.teams ?? []);
      } else {
        setTeams([]);
        reportError('sport_teams_load', tRes.reason);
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
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadLeagueData(selectedLeague);
  }, [selectedLeague, loadLeagueData]);

  const toggleFavorite = (team: SportTeam) => {
    if (!/^\d{1,8}$/.test(String(team.id))) return;
    void update((current) => {
      const exists = current.teams.some((t) => t.league === selectedLeague && t.id === String(team.id));
      if (!exists && current.teams.length >= MAX_FAVORITE_TEAMS) return current;
      const teamsNext = exists
        ? current.teams.filter((t) => !(t.league === selectedLeague && t.id === String(team.id)))
        : [
            ...current.teams,
            {
              league: selectedLeague,
              id: String(team.id),
              name: team.name,
              abbr: team.abbr ?? '',
              color: (team.color ?? '').replace('#', ''),
            },
          ];
      return { ...current, default_sport: current.default_sport || 'football', teams: teamsNext };
    });
  };

  const activeLeagueObj = leagues.find((l) => l.code === selectedLeague) || leagues[0];

  return {
    onOpenTvChannel,
    currentStep,
    setCurrentStep,
    selectedLeague,
    setSelectedLeague,
    favoriteTeams,
    isFavorite,
    voiceAlerts: voice,
    setVoiceAlerts: setVoice,
    notifyGoals: goalAlerts,
    setNotifyGoals: setGoalAlerts,
    preferredTvChannel: tvChannel,
    setPreferredTvChannel: setTvChannel,
    teams,
    standings,
    matches,
    isLoading,
    leagues,
    loadLeagueData,
    toggleFavorite,
    activeLeagueObj,
  };
}

export type FootballState = ReturnType<typeof useFootballModule>;
