const KEY = 'nuxiva.solar.session';
const TOKEN = /^[A-Za-z0-9_-]{16,256}$/;

export interface SolarSession {
  readonly session: string;
  readonly csrf: string;
}

export function parseSession(value: unknown): SolarSession | null {
  if (typeof value !== 'object' || value === null) {
    return null;
  }
  const { session, csrf } = value as Record<string, unknown>;
  if (typeof session !== 'string' || typeof csrf !== 'string' || !TOKEN.test(session) || csrf.length === 0 || csrf.length > 256) {
    return null;
  }
  return { session, csrf };
}

export function loadSession(storage: Pick<Storage, 'getItem'> = window.sessionStorage): SolarSession | null {
  const raw = storage.getItem(KEY);
  if (raw === null) {
    return null;
  }
  try {
    return parseSession(JSON.parse(raw));
  } catch {
    return null;
  }
}

export function saveSession(value: SolarSession, storage: Pick<Storage, 'setItem'> = window.sessionStorage): void {
  storage.setItem(KEY, JSON.stringify(value));
}

export function clearSession(storage: Pick<Storage, 'removeItem'> = window.sessionStorage): void {
  storage.removeItem(KEY);
}
