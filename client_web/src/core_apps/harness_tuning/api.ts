import { sendJson } from '../shared/http';
import { HarnessItem, IngestResult } from './types';

const BASE = '/api/v1/harness-tuning';

export const listUrl = (): string => `${BASE}/pending`;
export const decide = (id: string, approve: boolean) =>
  sendJson<{ readonly item: HarnessItem }>(`${BASE}/pending/${encodeURIComponent(id)}/decision`, 'POST', { approve });
export const ingest = () => sendJson<IngestResult>(`${BASE}/ingest`, 'POST');
