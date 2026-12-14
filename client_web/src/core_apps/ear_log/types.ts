export type EntryKind = 'command' | 'heard' | 'wake';
export type Verdict = '' | 'ok' | 'wrong';

export interface EarEntry {
  readonly id: string;
  readonly ts: number;
  readonly kind: EntryKind;
  readonly lang: string;
  readonly speaker: string;
  readonly score: number;
  readonly live: boolean;
  readonly dur: number;
  readonly text: string;
  readonly audio: boolean;
  readonly verdict: Verdict;
  readonly correction: string;
  readonly fixSpeaker: string;
  readonly note: string;
  readonly applied: boolean;
}

export interface EarLive {
  readonly available: boolean;
  readonly mode: 'auto' | 'on' | 'off';
  readonly active: boolean;
  readonly reason: string;
  readonly interval: number;
  readonly decodeMs: number;
  readonly load: number;
}

export interface EarStats {
  readonly total: number;
  readonly pending: number;
  readonly wrong: number;
  readonly audioMb: number;
}

export interface EarPerson {
  readonly slug: string;
  readonly name: string;
}

export interface EarJournal {
  readonly items: readonly EarEntry[];
  readonly stats: EarStats;
  readonly live: EarLive;
  readonly people: readonly EarPerson[];
}

export interface EarFilters {
  readonly kind: '' | 'command' | 'heard';
  readonly verdict: '' | 'pending' | 'ok' | 'wrong';
  readonly speaker: string;
  readonly query: string;
  readonly limit: number;
}

export interface FeedbackInput {
  readonly verdict: Verdict;
  readonly correction: string;
  readonly speaker: string;
  readonly note: string;
}

export interface DeepReviewMultiPass {
  readonly methods: readonly string[];
  readonly winner: string;
  readonly consensusText: string;
  readonly consensusAgreement: number;
  readonly neuralIsolator: boolean;
}

export interface DeepReviewItem {
  readonly id: string;
  readonly source: string;
  readonly agreement: number | null;
  readonly missed: number;
  readonly falseInstant: number;
  readonly tookS: number;
  readonly tunedCount: number;
  readonly multipass: DeepReviewMultiPass | null;
}

export interface DeepReviewSummary {
  readonly state: string;
  readonly reviewed: number;
  readonly pending: number;
  readonly agreement: number | null;
}

export interface DeepReviewFeed {
  readonly summary: DeepReviewSummary;
  readonly reviews: readonly DeepReviewItem[];
}

export interface IdiolectEntry {
  readonly spoken: string;
  readonly canonical: string;
  readonly confirmations: number;
  readonly rejections: number;
  readonly confidence: number;
  readonly approved: boolean;
  readonly active: boolean;
  readonly source: string;
  readonly updatedAt: number;
}

export interface IdiolectProsody {
  readonly wordsPerSec: number;
  readonly avgPauseS: number;
  readonly endSilenceS: number;
  readonly samples: number;
  readonly dominantLang: string;
}

export interface IdiolectProfile {
  readonly slug: string;
  readonly isGuest: boolean;
  readonly expiresAt: number | null;
  readonly prosody: IdiolectProsody;
  readonly entries: readonly IdiolectEntry[];
}

export interface IdiolectFeed {
  readonly profiles: readonly IdiolectProfile[];
  readonly people: readonly EarPerson[];
}

export interface EnrollmentStep {
  readonly index: number;
  readonly kind: 'word' | 'phrase';
  readonly text: string;
  readonly lang: string;
}

export interface EnrollmentScript {
  readonly lang: string;
  readonly assistant: string;
  readonly steps: readonly EnrollmentStep[];
}

export interface RoomTelemetry {
  readonly room: string;
  readonly baselineSnrDb: number;
  readonly currentSnrDb: number;
  readonly agreementAvg: number;
  readonly guardTriggers: number;
  readonly utterances: number;
  readonly driftAlert: boolean;
}

export interface TelemetrySnapshot {
  readonly rooms: readonly RoomTelemetry[];
  readonly ecapaReady: boolean;
  readonly tseReady: boolean;
  readonly crdtEntries: number;
}
