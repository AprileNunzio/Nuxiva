import { reportError } from '../../shared/errors/errorBus';
import { PilotActionRequest, PilotStatusSnapshot } from './types';

const PILOT_API_BASE = '/api/v1/pilot';

function sanitizeQuery(raw: string): string {
  return raw.replace(/[\u0000-\u001F\u007F]/g, '').trim().slice(0, 512);
}

export async function fetchPilotStatus(signal?: AbortSignal): Promise<PilotStatusSnapshot | null> {
  try {
    const res = await fetch(`${PILOT_API_BASE}/status`, {
      method: 'GET',
      credentials: 'same-origin',
      signal,
    });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    return (await res.json()) as PilotStatusSnapshot;
  } catch (err) {
    reportError('pilot_status_fetch_failed', err, 'warning');
    return null;
  }
}

export async function triggerKillSwitch(): Promise<PilotStatusSnapshot | null> {
  try {
    const res = await fetch(`${PILOT_API_BASE}/kill`, {
      method: 'POST',
      credentials: 'same-origin',
    });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    return (await res.json()) as PilotStatusSnapshot;
  } catch (err) {
    reportError('pilot_kill_switch_failed', err, 'critical');
    return null;
  }
}

export async function dispatchPilotAction(req: PilotActionRequest): Promise<PilotStatusSnapshot | null> {
  const cleanQuery = sanitizeQuery(req.targetQuery);
  if (!cleanQuery) {
    return null;
  }
  try {
    const res = await fetch(`${PILOT_API_BASE}/execute`, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ targetQuery: cleanQuery }),
    });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    return (await res.json()) as PilotStatusSnapshot;
  } catch (err) {
    reportError('pilot_execute_failed', err, 'warning');
    return null;
  }
}

export async function issuePairingTicket(nodeId: string): Promise<string | null> {
  const cleanId = sanitizeQuery(nodeId);
  if (!cleanId) {
    return null;
  }
  try {
    const res = await fetch(`${PILOT_API_BASE}/pair/issue`, {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ nodeId: cleanId, ttlMs: 60000 }),
    });
    if (!res.ok) {
      throw new Error(`HTTP ${res.status}`);
    }
    const data = await res.json();
    return JSON.stringify(data);
  } catch (err) {
    reportError('pilot_pair_issue_failed', err, 'warning');
    return null;
  }
}
