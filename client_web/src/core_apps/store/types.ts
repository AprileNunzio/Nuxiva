export interface StorePackage {
  id: string;
  category: string;
  title: string;
  description: string;
  size_gb: number;
  installed: boolean;
  removable: boolean;
  detect?: string;
  budget_ok?: boolean;
  source?: 'official' | 'custom';
  repository_id?: string;
  repository_name?: string;
}

export interface StoreResources {
  disk_free_gb: number;
  ram_total_gb: number;
}

export interface StoreRepository {
  id: string;
  name: string;
  url: string;
  description?: string;
  official: boolean;
  enabled: boolean;
  packages_count?: number;
  trust?: 'official' | 'trusted' | 'untrusted' | 'unsigned' | 'manual';
}

export interface StoreCatalogResponse {
  packages: StorePackage[];
  resources: StoreResources;
  repositories?: StoreRepository[];
}

export interface StoreInstallResponse {
  ok: boolean;
  id?: string;
  applying?: boolean;
  advisory?: boolean;
  can_force?: boolean;
  message?: string;
  error?: string;
  ram_total_gb?: number;
  recommended_ram_gb?: number;
}

export interface StoreApp {
  id: string;
  name: string;
  category: string;
  summary: string;
  license: string;
  homepage: string;
  disk_mb: number;
  ram_mb: number;
  state: 'available' | 'installed' | 'installing' | 'removing';
  installed: boolean;
  scriptable: boolean;
  heavy: boolean;
}

export interface StoreAppCategory {
  names: Record<string, string>;
  count: number;
}

export interface StoreAppsResponse {
  total: number;
  offset: number;
  apps: StoreApp[];
  categories: Record<string, StoreAppCategory>;
  installed_count: number;
  disk_free_gb: number;
}

export interface StoreAppJobResponse {
  status: 'accepted' | 'needs_confirmation' | 'blocked' | 'busy';
  blockers?: string[];
}

export interface StoreAppsHistory {
  intact: boolean;
  entries: { ts: number; actor: string; op: string; app: string; result: string }[];
}
