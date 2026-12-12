import { adminPath } from '../../../../shared/http/basePath';
import { reportError } from '../../../../shared/errors/errorBus';
import type { AccessInput, ApiResult, DiscoveredHost, FinishInput, Floor, Room, Selection, WizardStatus } from './types';

const CSRF_HEADER = 'X-Nuxiva-Request';
const GENERIC = 'cam.response.invalid';
const UNREACHABLE = 'cam.net.unreachable';

async function call<T>(path: string, method: string, body?: unknown): Promise<ApiResult<T>> {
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
    reportError('cameras_wizard_network_error', cause);
    return { ok: false, data: null, code: UNREACHABLE };
  }
}

export const startSession = (input: AccessInput) =>
  call<{ id: string }>('/api/cameras/wizard/sessions', 'POST', {
    host: input.host.trim(),
    port: input.port.trim() === '' ? 0 : Number(input.port),
    user: input.user,
    password: input.password,
    allow_basic_plain: input.allowBasic,
  });

export const sessionStatus = (id: string) =>
  call<WizardStatus>(`/api/cameras/wizard/sessions/${encodeURIComponent(id)}`, 'GET');

export const cancelSession = (id: string) =>
  call<{ ok: boolean }>(`/api/cameras/wizard/sessions/${encodeURIComponent(id)}`, 'DELETE');

export const commitSession = (id: string, selection: Selection, finish: FinishInput) =>
  call<{ id: string; name: string }>(`/api/cameras/wizard/sessions/${encodeURIComponent(id)}/commit`, 'POST', {
    name: finish.name.trim(),
    main: selection.main,
    sub: selection.sub,
    room_id: finish.roomId,
    retention_min: finish.retention,
    record: finish.record,
    enabled: finish.enabled,
    consent: finish.consent,
  });

export const discoverHosts = () =>
  call<{ network: string; found: DiscoveredHost[] }>('/api/cameras/discover', 'POST', { confirm: true, network: '' });

export const loadPlaces = () => call<{ rooms: Room[]; floors: Floor[] }>('/api/places', 'GET');
