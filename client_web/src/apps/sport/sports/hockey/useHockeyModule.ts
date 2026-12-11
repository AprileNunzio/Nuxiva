import { useEffect, useState } from 'react';
import { SportStep } from '../../types';
import { fetchSportsOverview, saveSportPrefs } from '../../api';
import { HockeyModuleProps, HockeyTeamStanding, HockeyMatch } from './model';

export function useHockeyModule({ onOpenTvChannel }: HockeyModuleProps) {
  const [currentStep, setCurrentStep] = useState<SportStep>('competition');
  const [selectedLeague, setSelectedLeague] = useState<string>('nhl');
  const [selectedDivision, setSelectedDivision] = useState<string>('Atlantic');
  const [favoriteTeams, setFavoriteTeams] = useState<string[]>([
    'New York Rangers',
    'Boston Bruins',
    'Edmonton Oilers',
    'HC Bolzano',
  ]);
  const [voiceAlerts, setVoiceAlerts] = useState<boolean>(true);
  const [goalHornAlerts, setGoalHornAlerts] = useState<boolean>(true);
  const [preferredTvChannel, setPreferredTvChannel] = useState<string>('Sky Sport Arena');
  const [saveSuccess, setSaveSuccess] = useState<boolean>(false);

  const leagues = [
    { code: 'nhl', name: 'NHL (National Hockey League)', flag: '🇺🇸 🇨🇦', count: 32, desc: 'Il campionato di hockey su ghiaccio più prestigioso al mondo' },
    { code: 'iihf', name: 'IIHF World Championship', flag: '🌍', count: 16, desc: 'Campionato Mondiale per Nazionali (Top Division)' },
    { code: 'chl', name: 'Champions Hockey League', flag: '🇪🇺', count: 24, desc: 'Torneo per club dei campioni d’Europa' },
    { code: 'alps_hl', name: 'Alps Hockey League & Serie A', flag: '🇮🇹 🇦🇹', count: 14, desc: 'Campionato italo-austriaco con HC Bolzano, Cortina, Renon, Asiago' },
  ];

  const matches: readonly HockeyMatch[] = [
    {
      id: 'h1',
      home: 'New York Rangers',
      away: 'Boston Bruins',
      homeScore: 3,
      awayScore: 2,
      status: 'in',
      period: 'P3',
      clock: "14:22",
      venue: 'Madison Square Garden, New York',
      tv: 'Sky Sport Arena',
      powerPlay: 'Power Play Rangers (5v4)',
      sogHome: 28,
      sogAway: 25,
      goals: [
        { period: 'P1', minute: "08:14", player: 'A. Panarin', team: 'New York Rangers', type: 'EV' },
        { period: 'P1', minute: "17:40", player: 'D. Pastrnak', team: 'Boston Bruins', type: 'PPG' },
        { period: 'P2', minute: "11:05", player: 'M. Zibanejad', team: 'New York Rangers', type: 'PPG' },
        { period: 'P2', minute: "19:12", player: 'B. Marchand', team: 'Boston Bruins', type: 'SHG' },
        { period: 'P3', minute: "04:30", player: 'A. Fox', team: 'New York Rangers', type: 'EV' },
      ],
    },
    {
      id: 'h2',
      home: 'Edmonton Oilers',
      away: 'Colorado Avalanche',
      homeScore: 4,
      awayScore: 3,
      status: 'in',
      period: 'OT',
      clock: "02:45",
      venue: 'Rogers Place, Edmonton',
      tv: 'NHL.tv',
      sogHome: 34,
      sogAway: 31,
      goals: [
        { period: 'P1', minute: "03:10", player: 'C. McDavid', team: 'Edmonton Oilers' },
        { period: 'P2', minute: "07:22", player: 'N. MacKinnon', team: 'Colorado Avalanche' },
        { period: 'P2', minute: "15:45", player: 'L. Draisaitl', team: 'Edmonton Oilers' },
        { period: 'P3', minute: "18:50", player: 'C. Makar', team: 'Colorado Avalanche' },
      ],
    },
    {
      id: 'h3',
      home: 'HC Bolzano',
      away: 'EC Red Bull Salzburg',
      homeScore: 2,
      awayScore: 1,
      status: 'post',
      period: 'Finale',
      clock: '60:00',
      venue: 'Sparkasse Arena, Bolzano',
      tv: 'DAZN',
      sogHome: 27,
      sogAway: 24,
      goals: [
        { period: 'P1', minute: "12:00", player: 'D. Frank', team: 'HC Bolzano' },
        { period: 'P3', minute: "16:40", player: 'L. Frigo', team: 'HC Bolzano' },
      ],
    },
    {
      id: 'h4',
      home: 'Toronto Maple Leafs',
      away: 'Florida Panthers',
      homeScore: 0,
      awayScore: 0,
      status: 'pre',
      period: 'In attesa',
      clock: 'Stanotte 01:00',
      venue: 'Scotiabank Arena, Toronto',
      tv: 'Sky Sport Arena',
      sogHome: 0,
      sogAway: 0,
      goals: [],
    },
  ];

  const nhlStandings: readonly HockeyTeamStanding[] = [
    { rank: 1, name: 'Florida Panthers', abbr: 'FLA', division: 'Atlantic', gp: 12, w: 9, l: 2, otl: 1, pts: 19, gf: 44, ga: 31, diff: +13 },
    { rank: 2, name: 'Boston Bruins', abbr: 'BOS', division: 'Atlantic', gp: 12, w: 8, l: 3, otl: 1, pts: 17, gf: 38, ga: 29, diff: +9 },
    { rank: 3, name: 'Toronto Maple Leafs', abbr: 'TOR', division: 'Atlantic', gp: 11, w: 7, l: 3, otl: 1, pts: 15, gf: 39, ga: 33, diff: +6 },
    { rank: 4, name: 'Tampa Bay Lightning', abbr: 'TBL', division: 'Atlantic', gp: 11, w: 7, l: 4, otl: 0, pts: 14, gf: 41, ga: 35, diff: +6 },
    { rank: 5, name: 'Detroit Red Wings', abbr: 'DET', division: 'Atlantic', gp: 11, w: 5, l: 5, otl: 1, pts: 11, gf: 31, ga: 34, diff: -3 },
    { rank: 6, name: 'Buffalo Sabres', abbr: 'BUF', division: 'Atlantic', gp: 12, w: 4, l: 7, otl: 1, pts: 9, gf: 35, ga: 43, diff: -8 },
    { rank: 7, name: 'Ottawa Senators', abbr: 'OTT', division: 'Atlantic', gp: 10, w: 4, l: 6, otl: 0, pts: 8, gf: 29, ga: 36, diff: -7 },
    { rank: 8, name: 'Montreal Canadiens', abbr: 'MTL', division: 'Atlantic', gp: 11, w: 3, l: 7, otl: 1, pts: 7, gf: 27, ga: 43, diff: -16 },

    { rank: 1, name: 'New York Rangers', abbr: 'NYR', division: 'Metropolitan', gp: 11, w: 8, l: 2, otl: 1, pts: 17, gf: 46, ga: 27, diff: +19 },
    { rank: 2, name: 'Carolina Hurricanes', abbr: 'CAR', division: 'Metropolitan', gp: 10, w: 8, l: 2, otl: 0, pts: 16, gf: 40, ga: 24, diff: +16 },
    { rank: 3, name: 'Washington Capitals', abbr: 'WSH', division: 'Metropolitan', gp: 10, w: 7, l: 3, otl: 0, pts: 14, gf: 37, ga: 28, diff: +9 },
    { rank: 4, name: 'New Jersey Devils', abbr: 'NJD', division: 'Metropolitan', gp: 13, w: 6, l: 5, otl: 2, pts: 14, gf: 42, ga: 41, diff: +1 },
    { rank: 5, name: 'New York Islanders', abbr: 'NYI', division: 'Metropolitan', gp: 11, w: 4, l: 5, otl: 2, pts: 10, gf: 26, ga: 32, diff: -6 },
    { rank: 6, name: 'Pittsburgh Penguins', abbr: 'PIT', division: 'Metropolitan', gp: 12, w: 4, l: 7, otl: 1, pts: 9, gf: 34, ga: 48, diff: -14 },
    { rank: 7, name: 'Philadelphia Flyers', abbr: 'PHI', division: 'Metropolitan', gp: 11, w: 4, l: 6, otl: 1, pts: 9, gf: 29, ga: 40, diff: -11 },
    { rank: 8, name: 'Columbus Blue Jackets', abbr: 'CBJ', division: 'Metropolitan', gp: 10, w: 3, l: 6, otl: 1, pts: 7, gf: 30, ga: 37, diff: -7 },

    { rank: 1, name: 'Winnipeg Jets', abbr: 'WPG', division: 'Central', gp: 11, w: 10, l: 1, otl: 0, pts: 20, gf: 50, ga: 26, diff: +24 },
    { rank: 2, name: 'Dallas Stars', abbr: 'DAL', division: 'Central', gp: 10, w: 7, l: 3, otl: 0, pts: 14, gf: 32, ga: 23, diff: +9 },
    { rank: 3, name: 'Minnesota Wild', abbr: 'MIN', division: 'Central', gp: 10, w: 6, l: 1, otl: 3, pts: 15, gf: 36, ga: 26, diff: +10 },
    { rank: 4, name: 'Colorado Avalanche', abbr: 'COL', division: 'Central', gp: 11, w: 5, l: 6, otl: 0, pts: 10, gf: 37, ga: 44, diff: -7 },
    { rank: 5, name: 'Utah Hockey Club', abbr: 'UTA', division: 'Central', gp: 11, w: 4, l: 5, otl: 2, pts: 10, gf: 31, ga: 38, diff: -7 },
    { rank: 6, name: 'St. Louis Blues', abbr: 'STL', division: 'Central', gp: 11, w: 5, l: 6, otl: 0, pts: 10, gf: 28, ga: 34, diff: -6 },
    { rank: 7, name: 'Nashville Predators', abbr: 'NSH', division: 'Central', gp: 11, w: 3, l: 7, otl: 1, pts: 7, gf: 27, ga: 38, diff: -11 },
    { rank: 8, name: 'Chicago Blackhawks', abbr: 'CHI', division: 'Central', gp: 12, w: 3, l: 7, otl: 2, pts: 8, gf: 31, ga: 39, diff: -8 },

    { rank: 1, name: 'Vegas Golden Knights', abbr: 'VGK', division: 'Pacific', gp: 11, w: 7, l: 3, otl: 1, pts: 15, gf: 48, ga: 34, diff: +14 },
    { rank: 2, name: 'Los Angeles Kings', abbr: 'LAK', division: 'Pacific', gp: 11, w: 6, l: 3, otl: 2, pts: 14, gf: 36, ga: 33, diff: +3 },
    { rank: 3, name: 'Edmonton Oilers', abbr: 'EDM', division: 'Pacific', gp: 11, w: 6, l: 4, otl: 1, pts: 13, gf: 30, ga: 34, diff: -4 },
    { rank: 4, name: 'Vancouver Canucks', abbr: 'VAN', division: 'Pacific', gp: 9, w: 4, l: 2, otl: 3, pts: 11, gf: 28, ga: 28, diff: 0 },
    { rank: 5, name: 'Calgary Flames', abbr: 'CGY', division: 'Pacific', gp: 10, w: 5, l: 4, otl: 1, pts: 11, gf: 31, ga: 32, diff: -1 },
    { rank: 6, name: 'Seattle Kraken', abbr: 'SEA', division: 'Pacific', gp: 11, w: 5, l: 5, otl: 1, pts: 11, gf: 34, ga: 32, diff: +2 },
    { rank: 7, name: 'Anaheim Ducks', abbr: 'ANA', division: 'Pacific', gp: 10, w: 4, l: 4, otl: 2, pts: 10, gf: 23, ga: 29, diff: -6 },
    { rank: 8, name: 'San Jose Sharks', abbr: 'SJS', division: 'Pacific', gp: 12, w: 3, l: 7, otl: 2, pts: 8, gf: 29, ga: 45, diff: -16 },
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
          if (hPrefs.preferred_tv_channel) setPreferredTvChannel(hPrefs.preferred_tv_channel);
        }
      })
      .catch(() => {});
  }, []);

  const handleSavePreferences = async (newFavs: string[]) => {
    try {
      await saveSportPrefs('household', {
        default_sport: 'hockey',
        favorite_teams: newFavs,
        voice_alerts: voiceAlerts,
        notify_goals: goalHornAlerts,
        preferred_tv_channel: preferredTvChannel,
      });
      setSaveSuccess(true);
      setTimeout(() => setSaveSuccess(false), 3000);
    } catch (err) {
      console.error('Errore salvataggio hockey:', err);
    }
  };

  const toggleFavorite = (teamName: string) => {
    const updated = favoriteTeams.includes(teamName)
      ? favoriteTeams.filter((t) => t !== teamName)
      : [...favoriteTeams, teamName];
    setFavoriteTeams(updated);
    void handleSavePreferences(updated);
  };

  const filteredStandings = nhlStandings.filter((s) => s.division === selectedDivision);

  return {
    onOpenTvChannel,
    currentStep,
    setCurrentStep,
    selectedLeague,
    setSelectedLeague,
    selectedDivision,
    setSelectedDivision,
    favoriteTeams,
    setFavoriteTeams,
    voiceAlerts,
    setVoiceAlerts,
    goalHornAlerts,
    setGoalHornAlerts,
    preferredTvChannel,
    setPreferredTvChannel,
    saveSuccess,
    setSaveSuccess,
    leagues,
    matches,
    nhlStandings,
    handleSavePreferences,
    toggleFavorite,
    filteredStandings,
  };
}

export type HockeyState = ReturnType<typeof useHockeyModule>;
