export interface OnboardingRelationPolicy {
  readonly canonical_relation: string;
  readonly inverse_relation: string;
  readonly role: string;
  readonly authorization: string;
  readonly membership: string;
}

export interface OnboardingLearnedFact {
  readonly id: string;
  readonly field: string;
  readonly value: string;
  readonly slot: string;
  readonly at: number;
}

export interface OnboardingReasoning {
  readonly action: string;
  readonly topic: string;
  readonly uncertainty: number;
  readonly self_answered: ReadonlyArray<string>;
  readonly candidates: ReadonlyArray<string>;
  readonly collision_slugs: ReadonlyArray<string>;
}

export interface OnboardingSnapshot {
  readonly active: boolean;
  readonly session_id?: string;
  readonly presenter_slug?: string;
  readonly target_name?: string;
  readonly target_slug?: string;
  readonly relation_hint?: string;
  readonly policy?: OnboardingRelationPolicy;
  readonly locked_track_id?: number | null;
  readonly phase?: string;
  readonly consent_granted?: boolean;
  readonly chat_opt_out?: boolean;
  readonly face_pct?: number;
  readonly traits_pct?: number;
  readonly voice_pct?: number;
  readonly overall_pct?: number;
  readonly observed_traits?: Readonly<Record<string, string | number | boolean>>;
  readonly learned_facts?: ReadonlyArray<OnboardingLearnedFact>;
  readonly reasoning?: OnboardingReasoning | null;
}
