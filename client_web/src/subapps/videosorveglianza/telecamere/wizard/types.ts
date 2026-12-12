export type WizardState = 'running' | 'done' | 'failed' | 'cancelled';
export type StreamRole = 'main' | 'sub' | 'third' | 'snapshot';

export interface WizardStream {
  readonly token: string;
  readonly name: string;
  readonly role: StreamRole;
  readonly uri: string;
  readonly codec: string;
  readonly width: number;
  readonly height: number;
  readonly fps: number;
  readonly bitrate_kbps: number;
  readonly audio: boolean;
  readonly verified: boolean;
}

export interface WizardAdvice {
  readonly stream: string;
  readonly topic: 'bitrate' | 'fps' | 'resolution' | 'codec' | 'sub_missing';
  readonly current: number;
  readonly wanted: number;
}

export interface WizardResult {
  readonly host: string;
  readonly method: 'onvif' | 'rtsp_probe' | 'manual';
  readonly brand: string;
  readonly device: {
    readonly vendor: string;
    readonly model: string;
    readonly firmware: string;
    readonly serial: string;
  };
  readonly streams: readonly WizardStream[];
  readonly capabilities: readonly string[];
  readonly warnings: readonly { readonly code: string }[];
  readonly advice?: readonly WizardAdvice[];
}

export interface WizardStatus {
  readonly id: string;
  readonly state: WizardState;
  readonly stage: string;
  readonly percent: number;
  readonly error: string;
  readonly result?: WizardResult;
}

export interface Room {
  readonly id: string;
  readonly name: string;
  readonly floor_id: string;
}

export interface Floor {
  readonly id: string;
  readonly name: string;
  readonly level: number;
}

export interface DiscoveredHost {
  readonly host: string;
  readonly onvif: boolean;
  readonly name: string;
  readonly ports: readonly number[];
  readonly known: boolean;
}

export interface AccessInput {
  readonly host: string;
  readonly port: string;
  readonly user: string;
  readonly password: string;
  readonly allowBasic: boolean;
}

export interface FinishInput {
  readonly name: string;
  readonly roomId: string;
  readonly retention: number;
  readonly record: boolean;
  readonly enabled: boolean;
  readonly consent: boolean;
}

export interface Selection {
  readonly main: string;
  readonly sub: string;
}

export interface ApiResult<T> {
  readonly ok: boolean;
  readonly data: T | null;
  readonly code: string;
}

export const STEPS = ['find', 'access', 'analyze', 'streams', 'finish'] as const;
export type StepId = (typeof STEPS)[number];
