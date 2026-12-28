import { sendJson } from '../shared/http';
import { AlgorithmDraft, AlgorithmTest, AnatomyConformanceReport, AnatomyNetworkAccess, AnatomyProviders, AnatomySnapshot } from './types';

export const catalogUrl = '/api/algorithms/catalog';
export const anatomyUrl = '/api/anatomy/algorithms';

const enc = (key: string) => key.split('/').map(encodeURIComponent).join('/');

export const setEnabled = (key: string, enabled: boolean) => sendJson(`/api/skills/${enc(key)}`, 'PUT', { enabled });
export const removeAlgorithm = (key: string) => sendJson(`/api/skills/${enc(key)}`, 'DELETE');
export const testAlgorithm = (key: string, text: string) => sendJson<AlgorithmTest>(`/api/skills/${enc(key)}/test`, 'POST', { text });
export const createAlgorithm = (draft: AlgorithmDraft) => sendJson<{ key: string }>('/api/skills', 'POST', draft);
export const generateAlgorithm = (description: string) => sendJson<{ key: string }>('/api/skills/generate', 'POST', { description });
export const saveAlgorithmCode = (key: string, code: string) => sendJson(`/api/skills/${enc(key)}/code`, 'PUT', { code });

export const rescanAnatomy = () => sendJson<AnatomySnapshot>('/api/anatomy/algorithms/rescan', 'POST', {});
export const selectAnatomyAlgorithm = (slot: string, algorithm_id: string) =>
  sendJson<AnatomySnapshot>('/api/anatomy/algorithms/select', 'PUT', { slot, algorithm_id });
export const selectAnatomyProfile = (profile: string, clear_overrides = false) =>
  sendJson<AnatomySnapshot>('/api/anatomy/profile', 'PUT', { profile, clear_overrides });
export const testAnatomyAlgorithm = (slot: string, algorithm_id: string) =>
  sendJson<AnatomyConformanceReport>('/api/anatomy/algorithms/test', 'POST', { slot, algorithm_id });
export const providersUrl = '/api/anatomy/providers';
export const setFallbackChain = (slot: string, fallbacks: readonly string[]) =>
  sendJson<AnatomySnapshot>('/api/anatomy/algorithms/chain', 'PUT', { slot, fallbacks });
export const setProviderParams = (slot: string, algorithm_id: string, params: Record<string, string | number | boolean>) =>
  sendJson<AnatomySnapshot>('/api/anatomy/providers/params', 'PUT', { slot, algorithm_id, params });
export const setProviderSecret = (slot: string, algorithm_id: string, name: string, value: string, password: string) =>
  sendJson<{ secrets_set: readonly string[] }>('/api/anatomy/providers/secret', 'PUT', { slot, algorithm_id, name, value, password });
export const setProviderNetwork = (slot: string, algorithm_id: string, hosts: readonly string[], password: string) =>
  sendJson<AnatomyNetworkAccess>('/api/anatomy/providers/network', 'PUT', { slot, algorithm_id, hosts, password });
export const deleteProviderSecret = (slot: string, algorithm_id: string, name: string, password: string) =>
  sendJson<{ secrets_set: readonly string[] }>('/api/anatomy/providers/secret', 'PUT', { slot, algorithm_id, name, delete: true, password });
export const applyAnatomyAutofit = (clear_overrides = false) =>
  sendJson<{ applied_profile: string; snapshot: AnatomySnapshot }>('/api/anatomy/autofit', 'POST', { clear_overrides });

export async function installNxpkgPackage(
  file: File,
  password: string,
  options: { allowUntrusted?: boolean; allowDowngrade?: boolean } = {}
): Promise<{ snapshot: AnatomySnapshot }> {
  const form = new FormData();
  form.append('file', file);
  form.append('password', password);
  if (options.allowUntrusted) form.append('allow_untrusted', 'INSTALL UNTRUSTED');
  if (options.allowDowngrade) form.append('allow_downgrade', '1');
  const res = await fetch('/api/anatomy/algorithms/install', {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'X-Nuxiva-Request': '1' },
    body: form
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.detail || 'install_failed');
  }
  return data;
}

export async function fetchAlgorithmCode(key: string): Promise<string> {
  const response = await fetch(`/api/skills/${enc(key)}/code`, { cache: 'no-store' });
  if (!response.ok) {
    throw new Error('code_unavailable');
  }
  return response.text();
}
export const egressUrl = '/api/egress';
export const setEgressApproval = (owner: string, hosts: readonly string[], password: string) =>
  sendJson<{ owner: string; declared: readonly string[]; approved: readonly string[] }>(egressUrl, 'PUT', { owner, hosts, password });
