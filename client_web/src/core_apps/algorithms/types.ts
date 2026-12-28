export type EntryKind = 'skill' | 'tool' | 'connector';

export interface CatalogEntry {
  readonly key: string;
  readonly ref: string;
  readonly kind: EntryKind;
  readonly name: string;
  readonly description: string;
  readonly group: string;
  readonly source: string;
  readonly manageable: boolean;
  readonly editable: boolean;
  readonly enabled: boolean;
  readonly uses?: number;
  readonly fails?: number;
  readonly examples?: readonly string[];
  readonly patterns?: readonly string[];
  readonly confirm?: boolean;
  readonly arguments?: readonly string[];
  readonly declares_requests?: boolean;
}

export interface Catalog {
  readonly entries: readonly CatalogEntry[];
  readonly counts: Readonly<Record<EntryKind, number>>;
  readonly categories: Readonly<Record<string, string>>;
  readonly errors: readonly unknown[];
  readonly generate: boolean;
}

export interface AlgorithmTest {
  readonly ok: boolean;
  readonly result?: unknown;
  readonly speech?: string;
  readonly error?: string;
  readonly matches: boolean;
  readonly total_ms: number;
}

export interface AlgorithmDraft {
  readonly name: string;
  readonly category: string;
  readonly description: string;
  readonly patterns: readonly string[];
  readonly examples: readonly string[];
  readonly code: string;
  readonly probe: string;
}

export interface AnatomyDomain {
  readonly id: string;
  readonly label_en: string;
  readonly label_it: string;
  readonly description_en?: string;
  readonly description_it?: string;
}

export interface AnatomyAlgorithm {
  readonly id: string;
  readonly name: string;
  readonly description: string;
  readonly version: string;
  readonly slot: string;
  readonly domain: string;
  readonly subdomain: string;
  readonly capability: string;
  readonly contract: string;
  readonly author: string;
  readonly license: string;
  readonly language: string;
  readonly is_default: boolean;
  readonly source: 'system' | 'store' | 'local';
  readonly requirements: {
    readonly ram_mb: number;
    readonly gpu: string;
    readonly platforms: readonly string[];
  };
  readonly config: AnatomyAlgorithmConfig;
}

export interface AnatomyParamSpec {
  readonly type: 'str' | 'int' | 'float' | 'bool';
  readonly label: string;
  readonly default: string | number | boolean;
  readonly min?: number;
  readonly max?: number;
  readonly choices?: readonly string[];
}

export interface AnatomyAlgorithmConfig {
  readonly params: Readonly<Record<string, AnatomyParamSpec>>;
  readonly secrets: readonly string[];
}

export interface AnatomyProviders {
  readonly snapshot: AnatomySnapshot;
  readonly secrets_set: Readonly<Record<string, readonly string[]>>;
  readonly network: Readonly<Record<string, AnatomyNetworkAccess>>;
}

export type EgressOwners = Readonly<Record<string, AnatomyNetworkAccess>>;

export interface AnatomyNetworkAccess {
  readonly declared: readonly string[];
  readonly approved: readonly string[];
}

export interface AnatomySlot {
  readonly slot: string;
  readonly domain: string;
  readonly subdomain: string;
  readonly capability: string;
  readonly default_algorithm: string;
  readonly active_algorithm: string;
  readonly selection_source: 'default' | 'profile' | 'user';
  readonly is_custom: boolean;
  readonly fallback_chain: readonly string[];
  readonly effective_chain: readonly string[];
  readonly params: Readonly<Record<string, Readonly<Record<string, string | number | boolean>>>>;
  readonly algorithms: readonly AnatomyAlgorithm[];
}

export interface AnatomyProfile {
  readonly id: string;
  readonly name: string;
  readonly name_it: string;
}

export interface AnatomySnapshot {
  readonly domains: readonly AnatomyDomain[];
  readonly slots: readonly AnatomySlot[];
  readonly profiles: readonly AnatomyProfile[];
  readonly active_profile: string;
  readonly counts: {
    readonly domains: number;
    readonly slots: number;
    readonly algorithms: number;
    readonly store_algorithms: number;
    readonly custom_selections: number;
    readonly errors: number;
  };
  readonly errors: readonly { readonly path: string; readonly error: string }[];
}

export interface AnatomyConformanceReport {
  readonly passed: boolean;
  readonly slot: string;
  readonly algorithm_id: string;
  readonly avg_latency_ms: number;
}

export interface AnatomyHardwareReport {
  readonly hardware: {
    readonly platform: string;
    readonly cpu_cores: number;
    readonly ram_gb: number;
    readonly has_gpu: boolean;
  };
  readonly recommended_profile: string;
}


