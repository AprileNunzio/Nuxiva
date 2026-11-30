import { sendJson } from '../shared/http';

export const approveTool = (toolId: string) => sendJson(`/api/mcp/tools/${encodeURIComponent(toolId)}/approve`, 'POST');

export const decideConsent = (consentId: string, approve: boolean) =>
  sendJson(`/api/mcp/consents/${encodeURIComponent(consentId)}/${approve ? 'approve' : 'deny'}`, 'POST');
