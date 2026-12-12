import { adminPath } from '../../../../shared/http/basePath';
import { reportError } from '../../../../shared/errors/errorBus';
import { MODES, type AlarmDraft, type ArmMode, type Outcome, type SceneRule, type SceneState } from './types';

const CSRF_HEADER = 'X-Nuxiva-Request';
const GENERIC = 'rule.input.invalid';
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
    reportError('cameras_alarm_network_error', cause);
    return { ok: false, data: null, code: UNREACHABLE };
  }
}

export const loadScene = () => call<SceneState>('/api/cameras/scene', 'GET');

export const saveMode = (mode: ArmMode) => call<{ mode: ArmMode }>('/api/cameras/scene/mode', 'PUT', { mode });

export const saveRules = (rules: readonly SceneRule[]) => call<{ rules: SceneRule[] }>('/api/cameras/scene/rules', 'PUT', { rules });

export const isMode = (value: string): value is ArmMode => (MODES as readonly string[]).includes(value);

export function buildRule(draft: AlarmDraft, label: string): SceneRule {
  const camera = draft.camera.toLowerCase().replace(/[^a-z0-9_-]+/g, '-').slice(0, 40);
  const id = `${draft.kind}-${camera || 'all'}`.slice(0, 40);
  return {
    id,
    name: label.slice(0, 80),
    enabled: true,
    kinds: [draft.kind],
    cameras: camera ? [camera] : [],
    rooms: [],
    zones: [],
    labels: [],
    min_confidence: 0.5,
    modes: [],
    occupancy: draft.emptyOnly ? 'empty' : 'any',
    window: null,
    cooldown_s: Math.max(0, Math.min(86400, Math.round(draft.cooldown))),
    actions: [{ type: 'notify', text: (draft.text.trim() || '{label} {camera}').slice(0, 400) }],
  };
}
