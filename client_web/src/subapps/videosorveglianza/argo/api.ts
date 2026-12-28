import { adminPath } from '../../../shared/http/basePath';
import { reportError } from '../../../shared/errors/errorBus';
import type { ArgoEvent, ArgoSettings, ArgoStatus, SettingsPatch } from './types';

const CSRF_HEADER = 'X-Nuxiva-Request';

async function request<T>(path: string, init: RequestInit = {}): Promise<T | null> {
  const res = await fetch(adminPath(path), {
    ...init,
    headers: { [CSRF_HEADER]: '1', ...(init.body ? { 'Content-Type': 'application/json' } : {}) },
    credentials: 'same-origin',
  });
  if (!res.ok) {
    throw new Error(`argo_request_failed_${res.status}`);
  }
  return (await res.json()) as T;
}

export async function fetchStatus(): Promise<ArgoStatus | null> {
  try {
    return await request<ArgoStatus>('/api/nvr/v2/status');
  } catch (cause) {
    reportError('argo_status_error', cause);
    return null;
  }
}

export async function fetchSettings(): Promise<ArgoSettings | null> {
  try {
    return await request<ArgoSettings>('/api/nvr/v2/settings');
  } catch (cause) {
    reportError('argo_settings_error', cause);
    return null;
  }
}

export async function saveSettings(patch: SettingsPatch): Promise<ArgoSettings | null> {
  try {
    return await request<ArgoSettings>('/api/nvr/v2/settings', { method: 'PUT', body: JSON.stringify(patch) });
  } catch (cause) {
    reportError('argo_settings_save_error', cause);
    return null;
  }
}

export async function fetchEvents(limit: number): Promise<ArgoEvent[]> {
  try {
    const data = await request<{ events: ArgoEvent[] }>(`/api/nvr/v2/events?limit=${Math.max(1, Math.min(200, Math.trunc(limit)))}`);
    return Array.isArray(data?.events) ? data.events : [];
  } catch (cause) {
    reportError('argo_events_error', cause);
    return [];
  }
}
