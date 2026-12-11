import { sendJson } from '../shared/http';
import { ApprovalItem } from './types';

const BASE = '/api/v1/outbound-approvals';

export const listUrl = (): string => `${BASE}/items`;
export const decide = (id: string, approve: boolean) =>
  sendJson<{ readonly item: ApprovalItem }>(`${BASE}/items/${encodeURIComponent(id)}/decision`, 'POST', { approve });
