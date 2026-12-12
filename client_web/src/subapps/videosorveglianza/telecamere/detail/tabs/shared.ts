import type { CameraOptions, Draft, Profile } from '../types';

export type Translate = (key: string, vars?: Record<string, string | number>) => string;

export interface TabProps {
  readonly profile: Profile;
  readonly draft: Draft;
  readonly t: Translate;
  readonly setOption: <K extends keyof CameraOptions>(key: K, value: CameraOptions[K]) => void;
  readonly setRecord: (patch: Partial<Draft['record']>) => void;
  readonly setAudio: (value: boolean) => void;
}

export function minutesLabel(t: Translate, minutes: number): string {
  if (minutes >= 1440) {
    return t('days', { n: Math.round(minutes / 1440) });
  }
  if (minutes >= 60) {
    return t('hours', { n: Math.round(minutes / 60) });
  }
  return t('minutes', { n: minutes });
}
