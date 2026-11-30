import { AppliedProfile, ProfileId, ProfileState } from './types';

const PROFILE_URL = '/api/hardware/profile';

export async function fetchProfileState(): Promise<ProfileState> {
  const response = await fetch(PROFILE_URL, { credentials: 'same-origin', cache: 'no-store', headers: { Accept: 'application/json' } });
  if (!response.ok) throw new Error(`profile_state_${response.status}`);
  return (await response.json()) as ProfileState;
}

export async function applyProfile(profile: ProfileId): Promise<AppliedProfile> {
  const response = await fetch(PROFILE_URL, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-Nuxiva-Request': '1' },
    body: JSON.stringify({ profile }),
  });
  if (!response.ok) throw new Error(`profile_apply_${response.status}`);
  return (await response.json()) as AppliedProfile;
}
