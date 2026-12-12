export const MODES = ['disarmed', 'home', 'away', 'night'] as const;
export type ArmMode = (typeof MODES)[number];

export const KINDS = ['person', 'package', 'vehicle', 'animal', 'motion', 'face', 'plate', 'sound', 'object'] as const;
export type AlarmKind = (typeof KINDS)[number];

export interface SceneAction {
  readonly type: string;
  readonly text?: string;
}

export interface SceneRule {
  readonly id: string;
  readonly name: string;
  readonly enabled: boolean;
  readonly kinds: readonly string[];
  readonly cameras: readonly string[];
  readonly rooms: readonly string[];
  readonly zones: readonly string[];
  readonly labels: readonly string[];
  readonly min_confidence: number;
  readonly modes: readonly string[];
  readonly occupancy: 'any' | 'empty' | 'occupied';
  readonly window: { readonly from_min: number; readonly to_min: number } | null;
  readonly cooldown_s: number;
  readonly actions: readonly SceneAction[];
}

export interface SceneState {
  readonly mode: ArmMode;
  readonly rules: readonly SceneRule[];
}

export interface Outcome<T> {
  readonly ok: boolean;
  readonly data: T | null;
  readonly code: string;
}

export interface AlarmDraft {
  readonly kind: AlarmKind;
  readonly camera: string;
  readonly text: string;
  readonly emptyOnly: boolean;
  readonly cooldown: number;
}
