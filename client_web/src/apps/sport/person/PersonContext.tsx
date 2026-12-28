import React, { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from 'react';
import { reportError } from '../../../shared/errors/errorBus';
import {
  blankPrefs,
  fetchSportsOverview,
  HOUSEHOLD_SLUG,
  saveSportPrefs,
  SportPreferences,
  SportsPerson,
} from '../api';

export type SaveState = 'idle' | 'saving' | 'saved' | 'error';

interface PersonValue {
  readonly people: readonly SportsPerson[];
  readonly slug: string;
  readonly setSlug: (slug: string) => void;
  readonly prefs: SportPreferences;
  readonly ready: boolean;
  readonly saveState: SaveState;
  readonly update: (change: (current: SportPreferences) => SportPreferences) => Promise<void>;
}

const STORAGE_KEY = 'nuxiva.sport.person';
const SLUG_PATTERN = /^[a-z0-9_][a-z0-9_-]{0,63}$/;

const PersonContext = createContext<PersonValue | null>(null);

const readStoredSlug = (): string => {
  const stored = window.localStorage.getItem(STORAGE_KEY) ?? '';
  return SLUG_PATTERN.test(stored) ? stored : HOUSEHOLD_SLUG;
};

export const SportPersonProvider: React.FC<{ readonly children: React.ReactNode }> = ({ children }) => {
  const [people, setPeople] = useState<SportsPerson[]>([]);
  const [all, setAll] = useState<Record<string, SportPreferences>>({});
  const [slug, setSlugState] = useState<string>(readStoredSlug);
  const [ready, setReady] = useState<boolean>(false);
  const [saveState, setSaveState] = useState<SaveState>('idle');
  const allRef = useRef<Record<string, SportPreferences>>({});
  const queue = useRef<Promise<void>>(Promise.resolve());
  const timer = useRef<number | null>(null);

  const commit = useCallback((next: Record<string, SportPreferences>) => {
    allRef.current = next;
    setAll(next);
  }, []);

  useEffect(() => {
    const controller = new AbortController();
    fetchSportsOverview()
      .then((overview) => {
        if (controller.signal.aborted) return;
        setPeople(overview.people);
        commit(overview.prefs);
        setSlugState((current) => (overview.people.some((p) => p.slug === current) ? current : HOUSEHOLD_SLUG));
        setReady(true);
      })
      .catch((cause) => {
        reportError('sport_overview_load', cause);
        setReady(true);
      });
    return () => {
      controller.abort();
      if (timer.current !== null) window.clearTimeout(timer.current);
    };
  }, [commit]);

  const setSlug = useCallback((next: string) => {
    if (!SLUG_PATTERN.test(next)) return;
    window.localStorage.setItem(STORAGE_KEY, next);
    setSlugState(next);
    setSaveState('idle');
  }, []);

  const update = useCallback(
    (change: (current: SportPreferences) => SportPreferences) => {
      const target = slug;
      const base = allRef.current[target] ?? blankPrefs();
      const optimistic = change(base);
      commit({ ...allRef.current, [target]: optimistic });
      setSaveState('saving');
      const run = async () => {
        try {
          const stored = await saveSportPrefs(target, optimistic);
          commit({ ...allRef.current, [target]: { ...blankPrefs(), ...stored } });
          setSaveState('saved');
          if (timer.current !== null) window.clearTimeout(timer.current);
          timer.current = window.setTimeout(() => setSaveState('idle'), 2500);
        } catch (cause) {
          reportError('sport_prefs_save', cause);
          commit({ ...allRef.current, [target]: base });
          setSaveState('error');
        }
      };
      queue.current = queue.current.then(run);
      return queue.current;
    },
    [slug, commit],
  );

  const prefs = useMemo(() => ({ ...blankPrefs(), ...(all[slug] ?? {}) }), [all, slug]);

  const value = useMemo<PersonValue>(
    () => ({ people, slug, setSlug, prefs, ready, saveState, update }),
    [people, slug, setSlug, prefs, ready, saveState, update],
  );

  return <PersonContext.Provider value={value}>{children}</PersonContext.Provider>;
};

export const useSportPerson = (): PersonValue => {
  const value = useContext(PersonContext);
  if (!value) throw new Error('SportPersonProvider mancante');
  return value;
};
