const BASE_URL = '/api/ai_studio/solar';
const MARK = { 'X-Nuxiva-Request': '1' };

export interface SolarAccount {
  uid: string;
  active: boolean;
  pending: string | null;
}

export interface SolarEntry {
  url: string;
  token: string;
}

export class SolarError extends Error {
  constructor(public readonly status: number) {
    super(`solar_${status}`);
  }
}

async function call<T>(path: string, init?: RequestInit): Promise<T> {
  const res = await fetch(`${BASE_URL}${path}`, { cache: 'no-store', ...init, headers: { ...MARK, ...(init?.headers ?? {}) } });
  if (!res.ok) throw new SolarError(res.status);
  return res.json() as Promise<T>;
}

export const solarEnter = (): Promise<SolarEntry> => call<SolarEntry>('/enter', { method: 'POST' });

export const solarAccounts = async (): Promise<SolarAccount[]> => {
  const data = await call<{ accounts: SolarAccount[] }>('/accounts');
  return Array.isArray(data.accounts) ? data.accounts : [];
};

export const solarGrant = (uid: string): Promise<unknown> => call(`/accounts/${encodeURIComponent(uid)}`, { method: 'PUT' });

export const solarRevoke = (uid: string): Promise<unknown> => call(`/accounts/${encodeURIComponent(uid)}`, { method: 'DELETE' });

export function submitToSolar(entry: SolarEntry): void {
  const target = 'nuxiva-solar';
  const opened = window.open('', target);
  if (opened) opened.opener = null;
  const form = document.createElement('form');
  form.method = 'POST';
  form.action = entry.url;
  form.target = target;
  const field = document.createElement('input');
  field.type = 'hidden';
  field.name = 'token';
  field.value = entry.token;
  form.appendChild(field);
  document.body.appendChild(form);
  form.submit();
  form.remove();
}
