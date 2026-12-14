import type { OnboardingSnapshot } from './types';

async function jsonRequest<T>(url: string, init?: RequestInit): Promise<T | null> {
  const res = await fetch(url, {
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json' },
    ...init,
  });
  if (!res.ok) {
    return null;
  }
  return (await res.json()) as T;
}

export function fetchActiveOnboarding(): Promise<OnboardingSnapshot | null> {
  return jsonRequest<OnboardingSnapshot>('/api/people/onboarding/active');
}

export function sendOnboardingConsent(granted: boolean): Promise<OnboardingSnapshot | null> {
  return jsonRequest<OnboardingSnapshot>('/api/people/onboarding/consent', {
    method: 'POST',
    body: JSON.stringify({ granted }),
  });
}

export function sendOnboardingPauseChat(optOut: boolean): Promise<OnboardingSnapshot | null> {
  return jsonRequest<OnboardingSnapshot>('/api/people/onboarding/pause-chat', {
    method: 'POST',
    body: JSON.stringify({ opt_out: optOut }),
  });
}

export function abortOnboarding(): Promise<{ aborted: boolean } | null> {
  return jsonRequest<{ aborted: boolean }>('/api/people/onboarding/abort', {
    method: 'POST',
  });
}

export function undoOnboardingFact(factId: string): Promise<{ ok: boolean; snapshot?: OnboardingSnapshot } | null> {
  return jsonRequest<{ ok: boolean; snapshot?: OnboardingSnapshot }>(
    `/api/people/onboarding/fact/${encodeURIComponent(factId)}`,
    { method: 'DELETE' },
  );
}
