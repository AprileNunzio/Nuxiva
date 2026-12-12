import { adminPath } from '../../../../shared/http/basePath';
import { reportError } from '../../../../shared/errors/errorBus';
import type { Outcome, ZoneOptions } from './types';

const CSRF_HEADER = 'X-Nuxiva-Request';
const GENERIC = 'cam.options.invalid';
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
    const code = payload?.detail?.code;
    return { ok: false, data: null, code: typeof code === 'string' ? code : GENERIC };
  } catch (cause) {
    reportError('cameras_zones_network_error', cause);
    return { ok: false, data: null, code: UNREACHABLE };
  }
}

const base = (sourceId: string): string => `/api/cameras/source/${encodeURIComponent(sourceId)}/options`;

export const loadZones = (sourceId: string) => call<ZoneOptions>(base(sourceId), 'GET');

export const saveZones = (sourceId: string, patch: Partial<ZoneOptions>) => call<ZoneOptions>(base(sourceId), 'PUT', patch);
