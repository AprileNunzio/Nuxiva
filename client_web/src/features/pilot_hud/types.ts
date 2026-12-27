export type KillSwitchState = 'idle' | 'active' | 'halted_by_user' | 'halted_by_security';

export interface PilotStatusSnapshot {
  readonly state: KillSwitchState;
  readonly ownerVerified: boolean;
  readonly actionsRemaining: number;
  readonly piiRedactedCount: number;
  readonly activeAppLabel: string;
}

export interface PilotActionRequest {
  readonly targetQuery: string;
}
