export interface CameraOptions {
  readonly alias: string;
  readonly room: string;
  readonly rotate: number;
  readonly mirror: boolean;
  readonly fps: number;
  readonly width: number;
  readonly motion: boolean;
  readonly sensitivity: number;
  readonly photo_on_motion: boolean;
  readonly hidden: boolean;
  readonly favorite: boolean;
  readonly auto_widget: boolean;
  readonly diary: boolean;
  readonly listen: boolean;
  readonly record_mode: 'events' | 'continuous';
  readonly buffer_min: number;
  readonly audio_transcript: boolean;
  readonly detectors: readonly string[];
}

export interface RecordView {
  readonly available: boolean;
  readonly reason: string;
  readonly enabled: boolean;
  readonly record: boolean;
  readonly consent: boolean;
  readonly retention_min: number;
  readonly recording: boolean;
}

export interface AudioView {
  readonly available: boolean;
  readonly record: boolean;
  readonly allowed: boolean;
  readonly private: boolean;
  readonly reason: string;
}

export interface EventRow {
  readonly at: number;
  readonly kind: string;
  readonly text: string;
}

export interface Profile {
  readonly id: string;
  readonly name: string;
  readonly kind: string;
  readonly options: CameraOptions;
  readonly record: RecordView;
  readonly audio: AudioView;
  readonly engine: { readonly engine: string; readonly state: string };
  readonly choices: {
    readonly retentions: readonly number[];
    readonly buffers: readonly number[];
    readonly modes: readonly string[];
    readonly detectors: readonly string[];
    readonly event_days: readonly number[];
  };
  readonly recent: readonly EventRow[];
}

export interface Draft {
  readonly options: CameraOptions;
  readonly record: Pick<RecordView, 'enabled' | 'record' | 'consent' | 'retention_min'>;
  readonly audioRecord: boolean;
}

export interface Outcome<T> {
  readonly ok: boolean;
  readonly data: T | null;
  readonly code: string;
}

export type TabId = 'general' | 'recording' | 'audio' | 'detection' | 'image' | 'zones' | 'advanced';
export const TABS: readonly TabId[] = ['general', 'recording', 'audio', 'detection', 'image', 'zones', 'advanced'];
