import { useCallback } from 'react';
import { SportId } from '../types';
import { useSportPerson } from './PersonContext';

export function usePersonPicks(sport: SportId) {
  const { prefs, update } = useSportPerson();
  const picks = prefs.picks[sport] ?? [];

  const toggle = useCallback(
    (name: string) =>
      update((current) => {
        const existing = current.picks[sport] ?? [];
        const next = existing.includes(name) ? existing.filter((n) => n !== name) : [...existing, name];
        return { ...current, default_sport: current.default_sport || sport, picks: { ...current.picks, [sport]: next } };
      }),
    [sport, update],
  );

  const tvChannel = prefs.tv[sport] ?? '';

  const setTvChannel = useCallback(
    (channel: string) => update((current) => ({ ...current, tv: { ...current.tv, [sport]: channel } })),
    [sport, update],
  );

  const setVoice = useCallback((voice: boolean) => update((current) => ({ ...current, voice })), [update]);

  const setGoalAlerts = useCallback(
    (goals: boolean) => update((current) => ({ ...current, alerts: { ...current.alerts, goals } })),
    [update],
  );

  return { picks, toggle, tvChannel, setTvChannel, voice: prefs.voice, setVoice, goalAlerts: prefs.alerts.goals, setGoalAlerts };
}
