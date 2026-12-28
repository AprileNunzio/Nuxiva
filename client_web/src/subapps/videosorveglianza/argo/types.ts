export const MODES = ['balanced', 'saver', 'accuracy'] as const;
export type ArgoMode = (typeof MODES)[number];

export const LANGUAGES = ['it', 'en', 'fr', 'es'] as const;

export interface CameraPlan {
  readonly id: string;
  readonly record: boolean;
  readonly analysis: boolean;
  readonly provider: string;
  readonly model: string;
  readonly analysis_fps: number;
  readonly reason: string;
}

export interface ArgoProfile {
  readonly plans: readonly CameraPlan[];
  readonly warnings: readonly string[];
  readonly analyzed: number;
}

export interface ArgoStatus {
  readonly running: boolean;
  readonly installed: boolean;
  readonly profile: ArgoProfile | null;
  readonly events: Record<string, number>;
}

export interface ArgoSettings {
  readonly mode: ArgoMode;
  readonly language: string;
  readonly biometrics: boolean;
  readonly integration: { readonly nuxiva: boolean; readonly mqtt: boolean };
  readonly telegram: { readonly enabled: boolean; readonly configured: boolean; readonly chat: string };
}

export interface ArgoEvent {
  readonly id: string;
  readonly camera: string;
  readonly label: string;
  readonly start_ms: number;
  readonly score_permille: number;
}

export type SettingsPatch = Partial<{
  mode: ArgoMode;
  language: string;
  biometrics: boolean;
  nuxiva_integration: boolean;
  mqtt: boolean;
  telegram_enabled: boolean;
  telegram_token: string;
  telegram_chat: string;
}>;
