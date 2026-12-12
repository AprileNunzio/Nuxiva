export type ZoneTarget = 'visitor_zone' | 'gate_zone' | 'privacy_masks';

export const TARGETS: readonly ZoneTarget[] = ['visitor_zone', 'gate_zone', 'privacy_masks'];

export type Rect = readonly [number, number, number, number];

export interface ZoneOptions {
  readonly visitor_zone: readonly (readonly [number, number])[];
  readonly gate_zone: readonly (readonly [number, number])[];
  readonly privacy_masks: readonly Rect[];
  readonly auto_widget: boolean;
}

export interface Outcome<T> {
  readonly ok: boolean;
  readonly data: T | null;
  readonly code: string;
}
