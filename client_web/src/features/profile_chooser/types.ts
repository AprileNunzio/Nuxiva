export type ProfileId = 'light' | 'full';
export type BrainChoice = 'local' | 'cloud' | 'local_small' | 'none';
export type SttChoice = 'local' | 'online' | 'local_small';

export interface MachineSignals {
  readonly ram_gb: number;
  readonly cores: number;
  readonly vram_gb: number;
  readonly local_models: number;
  readonly cloud_ready: number;
  readonly brain_latency_ms: number | null;
  readonly stt_mode: string;
}

export interface Recommendation {
  readonly capacity: number;
  readonly profile: ProfileId;
  readonly brain: BrainChoice;
  readonly stt: SttChoice;
  readonly reasons: readonly string[];
}

export interface FeatureRow {
  readonly id: string;
  readonly name: string;
  readonly icon: string;
  readonly category: string;
  readonly light: boolean;
}

export interface ProfileState {
  readonly current: ProfileId;
  readonly chosen: boolean;
  readonly signals: MachineSignals;
  readonly recommendation: Recommendation;
  readonly features: readonly FeatureRow[];
}

export interface AppliedProfile {
  readonly profile: ProfileId;
  readonly off: readonly string[];
  readonly restored: readonly string[];
}
