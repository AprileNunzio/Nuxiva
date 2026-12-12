import { useCallback, useEffect, useMemo, useState } from 'react';
import { draftOf, loadProfile, saveProfile } from './api';
import type { CameraOptions, Draft, Profile } from './types';

export interface ProfileState {
  readonly profile: Profile | null;
  readonly draft: Draft | null;
  readonly dirty: boolean;
  readonly busy: boolean;
  readonly error: string;
  readonly saved: boolean;
  readonly setOption: <K extends keyof CameraOptions>(key: K, value: CameraOptions[K]) => void;
  readonly setRecord: (patch: Partial<Draft['record']>) => void;
  readonly setAudio: (value: boolean) => void;
  readonly save: () => Promise<void>;
  readonly reset: () => void;
}

export function useProfile(sourceId: string): ProfileState {
  const [profile, setProfile] = useState<Profile | null>(null);
  const [draft, setDraft] = useState<Draft | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    let alive = true;
    setProfile(null);
    setDraft(null);
    void loadProfile(sourceId).then((res) => {
      if (!alive) {
        return;
      }
      if (res.ok && res.data) {
        setProfile(res.data);
        setDraft(draftOf(res.data));
        setError('');
      } else {
        setError(res.code);
      }
    });
    return () => {
      alive = false;
    };
  }, [sourceId]);

  const dirty = useMemo(() => Boolean(profile && draft && JSON.stringify(draftOf(profile)) !== JSON.stringify(draft)), [profile, draft]);

  const touch = useCallback((update: (current: Draft) => Draft) => {
    setDraft((current) => (current ? update(current) : current));
    setSaved(false);
  }, []);

  const setOption = useCallback(
    <K extends keyof CameraOptions>(key: K, value: CameraOptions[K]) => touch((d) => ({ ...d, options: { ...d.options, [key]: value } })),
    [touch],
  );
  const setRecord = useCallback((patch: Partial<Draft['record']>) => touch((d) => ({ ...d, record: { ...d.record, ...patch } })), [touch]);
  const setAudio = useCallback((value: boolean) => touch((d) => ({ ...d, audioRecord: value })), [touch]);

  const save = useCallback(async () => {
    if (!profile || !draft) {
      return;
    }
    setBusy(true);
    const res = await saveProfile(sourceId, draft, profile.record.available, profile.audio.available);
    setBusy(false);
    if (res.ok && res.data) {
      setProfile(res.data);
      setDraft(draftOf(res.data));
      setError('');
      setSaved(true);
    } else {
      setError(res.code);
    }
  }, [profile, draft, sourceId]);

  const reset = useCallback(() => {
    if (profile) {
      setDraft(draftOf(profile));
      setSaved(false);
      setError('');
    }
  }, [profile]);

  return { profile, draft, dirty, busy, error, saved, setOption, setRecord, setAudio, save, reset };
}
