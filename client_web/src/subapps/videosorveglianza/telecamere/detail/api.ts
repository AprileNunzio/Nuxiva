import { adminPath } from '../../../../shared/http/basePath';
import { reportError } from '../../../../shared/errors/errorBus';
import type { Draft, Outcome, Profile } from './types';

const CSRF_HEADER = 'X-Nuxiva-Request';
const GENERIC = 'cam.profile.invalid';
const UNREACHABLE = 'cam.net.unreachable';

async function call<T>(path: string, method: string, body?: unknown): Promise<Outcome<T>> {
  try {
    const res = await fetch(adminPath(path), {
      method,
      headers: { [CSRF_HEADER]: '1', ...(body === undefined ? {} : { 'Content-Type': 'application/json' }) },
      body: body === undefined ? undefined : JSON.stringify(body),
    });
    const payload = await res.json().catch(() => null);
    if (res.ok) {
      return { ok: true, data: payload as T, code: '' };
    }
    const detail = payload?.detail;
    const code = typeof detail === 'string' ? detail : detail?.code;
    return { ok: false, data: null, code: typeof code === 'string' ? code : GENERIC };
  } catch (cause) {
    reportError('cameras_profile_network_error', cause);
    return { ok: false, data: null, code: UNREACHABLE };
  }
}

const base = (id: string): string => `/api/cameras/source/${encodeURIComponent(id)}/profile`;

export const loadProfile = (id: string) => call<Profile>(base(id), 'GET');

export function saveProfile(id: string, draft: Draft, includeRecord: boolean, includeAudio: boolean) {
  const { alias, room, rotate, mirror, fps, width, motion, sensitivity, photo_on_motion, hidden, favorite, auto_widget, diary, listen, record_mode, buffer_min, audio_transcript, detectors } = draft.options;
  return call<Profile>(base(id), 'PUT', {
    options: { alias, room, rotate, mirror, fps, width, motion, sensitivity, photo_on_motion, hidden, favorite, auto_widget, diary, listen, record_mode, buffer_min, audio_transcript, detectors },
    ...(includeRecord ? { record: draft.record } : {}),
    ...(includeAudio ? { audio: { record: draft.audioRecord } } : {}),
  });
}

export const draftOf = (profile: Profile): Draft => ({
  options: profile.options,
  record: {
    enabled: profile.record.enabled,
    record: profile.record.record,
    consent: profile.record.consent,
    retention_min: profile.record.retention_min,
  },
  audioRecord: profile.audio.record,
});
