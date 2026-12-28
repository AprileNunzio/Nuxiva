import { StoreAppJobResponse, StoreAppsHistory, StoreAppsResponse, StoreCatalogResponse, StoreInstallResponse, StoreRepository } from './types';

export async function fetchStoreCatalog(): Promise<StoreCatalogResponse> {
  const res = await fetch('/api/store/packages', {
    credentials: 'same-origin',
    cache: 'no-store'
  });
  if (!res.ok) {
    throw new Error('fetch_catalog_failed');
  }
  return res.json();
}

export async function fetchStoreRepositories(): Promise<StoreRepository[]> {
  const res = await fetch('/api/store/repositories', {
    credentials: 'same-origin',
    cache: 'no-store'
  });
  if (!res.ok) {
    throw new Error('fetch_repositories_failed');
  }
  const data = await res.json();
  return data.repositories || [];
}

export async function addStoreRepository(payload: {
  name: string;
  url: string;
  description?: string;
  packages?: any[];
}): Promise<StoreRepository> {
  const res = await fetch('/api/store/repositories', {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      'X-Nuxiva-Request': '1'
    },
    body: JSON.stringify(payload)
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.detail || data.error || 'add_repository_failed');
  }
  return data.repository;
}

export async function deleteStoreRepository(repoId: string): Promise<void> {
  const res = await fetch(`/api/store/repositories/${encodeURIComponent(repoId)}`, {
    method: 'DELETE',
    credentials: 'same-origin',
    headers: {
      'X-Nuxiva-Request': '1'
    }
  });
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    throw new Error(data.detail || data.error || 'delete_repository_failed');
  }
}

export async function refreshStoreRepository(repoId: string): Promise<void> {
  const res = await fetch(`/api/store/repositories/${encodeURIComponent(repoId)}/refresh`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'X-Nuxiva-Request': '1' }
  });
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    throw new Error(data.detail || data.error || 'refresh_repository_failed');
  }
}

export async function installPackage(itemId: string, force: boolean = false, acceptRisk: boolean = false): Promise<StoreInstallResponse> {
  const res = await fetch(`/api/store/packages/${encodeURIComponent(itemId)}/install`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      'X-Nuxiva-Request': '1'
    },
    body: JSON.stringify({ force, accept_risk: acceptRisk })
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.detail || data.error || 'install_failed');
  }
  return data;
}

export async function uninstallPackage(itemId: string): Promise<void> {
  const res = await fetch(`/api/store/packages/${encodeURIComponent(itemId)}/uninstall`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: {
      'Content-Type': 'application/json',
      'X-Nuxiva-Request': '1'
    }
  });
  if (!res.ok) {
    const data = await res.json().catch(() => ({}));
    throw new Error(data.detail || data.error || 'uninstall_failed');
  }
}

export async function fetchStoreApps(params: { query: string; category: string; state: string; offset: number; limit: number }): Promise<StoreAppsResponse> {
  const qs = new URLSearchParams({
    query: params.query,
    category: params.category,
    state: params.state,
    offset: String(params.offset),
    limit: String(params.limit)
  });
  const res = await fetch(`/api/store/apps?${qs.toString()}`, { credentials: 'same-origin', cache: 'no-store' });
  if (!res.ok) {
    throw new Error('fetch_apps_failed');
  }
  return res.json();
}

export async function runStoreApp(appId: string, op: 'install' | 'uninstall', approved: boolean): Promise<StoreAppJobResponse> {
  const res = await fetch(`/api/store/apps/${encodeURIComponent(appId)}/${op}`, {
    method: 'POST',
    credentials: 'same-origin',
    headers: { 'Content-Type': 'application/json', 'X-Nuxiva-Request': '1' },
    body: JSON.stringify({ approved })
  });
  const data = await res.json().catch(() => ({}));
  if (!res.ok) {
    throw new Error(data.detail || (data.blockers || []).join(', ') || `${op}_failed`);
  }
  return data;
}

export async function fetchStoreAppsHistory(): Promise<StoreAppsHistory> {
  const res = await fetch('/api/store/apps/history', { credentials: 'same-origin', cache: 'no-store' });
  if (!res.ok) {
    throw new Error('fetch_history_failed');
  }
  return res.json();
}
