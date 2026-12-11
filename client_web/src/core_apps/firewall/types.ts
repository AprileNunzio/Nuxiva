export interface FirewallPolicy {
  readonly mode: string;
  readonly allow_lan: boolean;
  readonly allow_ping: boolean;
  readonly auto_block: boolean;
  readonly auto_block_severity: string;
  readonly auto_block_minutes: number;
  readonly ai_analysis: boolean;
  readonly autonomy: string;
  readonly tarpit: boolean;
  readonly honeypot: boolean;
  readonly quarantine: boolean;
  readonly country_block: boolean;
  readonly country_threshold: number;
  readonly home_countries: readonly string[];
  readonly max_actions_per_hour: number;
  readonly max_block_minutes: number;
  readonly geo_updates: boolean;
}

export interface FirewallRule {
  readonly id: string;
  readonly action: string;
  readonly direction: string;
  readonly protocol: string;
  readonly sources: readonly string[];
  readonly destinations: readonly string[];
  readonly ports: readonly string[];
  readonly interface: string;
  readonly rate: string;
  readonly comment: string;
  readonly enabled: boolean;
  readonly priority: number;
  readonly expires: number;
}

export interface FirewallBlock {
  readonly address: string;
  readonly expires: number;
  readonly reason: string;
}

export interface FirewallAlert {
  readonly kind: string;
  readonly severity: string;
  readonly src: string;
  readonly dst: string;
  readonly count: number;
  readonly detail: string;
  readonly at: number;
}

export interface FirewallOverview {
  readonly policy: FirewallPolicy;
  readonly rules: readonly FirewallRule[];
  readonly blocks: readonly FirewallBlock[];
  readonly alerts: readonly FirewallAlert[];
  readonly status: { readonly ok: boolean | null; readonly error: string; readonly available: boolean; readonly confirm_by: number };
  readonly engine: { readonly connected: boolean };
}

export interface RuleDraft {
  readonly action: string;
  readonly direction: string;
  readonly protocol: string;
  readonly ports: readonly string[];
  readonly sources: readonly string[];
  readonly comment: string;
}

export interface DefenseIncident {
  readonly id: string;
  readonly kinds: readonly string[];
  readonly stage: string;
  readonly level: string;
  readonly country: string | null;
  readonly src: string;
  readonly targets: readonly string[];
}

export interface DefenseResponse {
  readonly key: string;
  readonly kind: string;
  readonly target: string;
  readonly expires: number;
  readonly auto: boolean;
  readonly reason: string;
}

export interface GeoStatus {
  readonly loaded: boolean;
  readonly rows: number;
  readonly updated: number;
  readonly month: string;
  readonly attribution: string;
}

export interface DefenseState {
  readonly posture: string;
  readonly incidents: readonly DefenseIncident[];
  readonly responses: readonly DefenseResponse[];
  readonly geo: GeoStatus;
  readonly journal_ok: boolean;
}

export interface TrustedDevice {
  readonly address: string;
  readonly label: string;
  readonly since: number;
  readonly by: string;
  readonly online: boolean;
}

export interface TrustRequest {
  readonly id: string;
  readonly code: string;
  readonly addresses: readonly string[];
  readonly label: string;
  readonly risks: readonly string[];
  readonly expires: number;
}

export interface JournalEntry {
  readonly at: number;
  readonly action: string;
  readonly kind: string;
  readonly target: string;
  readonly by: string;
  readonly ok: boolean;
  readonly detail?: string;
  readonly hash: string;
}

export interface JournalState {
  readonly entries: readonly JournalEntry[];
  readonly intact: boolean;
}

export interface DnsList {
  readonly id: string;
  readonly category: string;
  readonly entries: number;
  readonly url: string;
}

export interface DnsConfig {
  readonly enabled: boolean;
  readonly mode: string;
  readonly upstreams: readonly string[];
  readonly allow: readonly string[];
  readonly deny: readonly string[];
  readonly clients: readonly string[];
  readonly rate_per_sec: number;
  readonly rebinding_protection: boolean;
  readonly cname_inspection: boolean;
  readonly log_queries: boolean;
  readonly lists: readonly DnsList[];
}

export interface DnsEntry {
  readonly at: number;
  readonly client: string;
  readonly name: string;
  readonly qtype: number;
  readonly action: string;
}

export interface DnsStats {
  readonly total: number;
  readonly blocked: number;
  readonly cached: number;
  readonly forwarded: number;
  readonly failed: number;
  readonly limited: number;
  readonly rebinding: number;
  readonly listed_domains: number;
  readonly categories: Readonly<Record<string, number>>;
  readonly top_blocked: readonly { readonly name: string; readonly count: number }[];
  readonly recent: readonly DnsEntry[];
}

export interface DnsPreset {
  readonly id: string;
  readonly title: string;
  readonly url: string;
  readonly category: string;
}

export interface DnsStatus {
  readonly installed: boolean;
  readonly running: boolean;
  readonly config: DnsConfig;
  readonly stats: Partial<DnsStats>;
  readonly presets: readonly DnsPreset[];
  readonly address: string;
}

export interface DnsLookup {
  readonly name: string;
  readonly rcode: number;
  readonly addresses: readonly string[];
  readonly blocked: boolean;
}

export interface ScanItem {
  readonly id: string;
  readonly name: string;
  readonly size: number;
  readonly at: number;
  readonly source: string;
  readonly verdict: string;
  readonly findings: readonly string[];
}

export interface ScanStatus {
  readonly engines: { readonly native: boolean; readonly clamav: boolean };
  readonly stats: Readonly<Record<'scanned' | 'blocked' | 'suspicious' | 'oversize' | 'errors', number>>;
  readonly quarantine: readonly ScanItem[];
}
