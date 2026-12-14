import { asList, asObject, flag, num, sendJson, text } from '../shared/http';
import {
  DeepReviewFeed,
  DeepReviewItem,
  DeepReviewMultiPass,
  EarEntry,
  EarFilters,
  EarJournal,
  EarLive,
  EarPerson,
  EarStats,
  EnrollmentScript,
  EnrollmentStep,
  EntryKind,
  FeedbackInput,
  IdiolectEntry,
  IdiolectFeed,
  IdiolectProfile,
  RoomTelemetry,
  TelemetrySnapshot,
  Verdict,
} from './types';

const KINDS: readonly EntryKind[] = ['command', 'heard', 'wake'];
const VERDICTS: readonly Verdict[] = ['', 'ok', 'wrong'];
const MODES = ['auto', 'on', 'off'] as const;
const SLUG = /^[a-z0-9][a-z0-9-]{0,40}$/;
const ID = /^[0-9a-f]{12}$/;

export const journalUrl = (filters: EarFilters): string => {
  const params = new URLSearchParams({ limit: String(Math.max(1, Math.min(200, filters.limit))) });
  if (filters.kind) params.set('kind', filters.kind);
  if (filters.verdict) params.set('verdict', filters.verdict);
  if (filters.speaker) params.set('speaker', filters.speaker);
  if (filters.query.trim()) params.set('q', filters.query.trim().slice(0, 80));
  return `/api/ear/journal?${params.toString()}`;
};

export const audioUrl = (id: string): string => (ID.test(id) ? `/api/ear/journal/${id}/audio` : '');

const entry = (raw: unknown): EarEntry | null => {
  const row = asObject(raw);
  const id = text(row.id);
  const kind = text(row.kind) as EntryKind;
  const verdict = text(row.verdict) as Verdict;
  if (!ID.test(id) || !KINDS.includes(kind)) return null;
  const speaker = text(row.speaker);
  const fix = text(row.fix_speaker);
  return {
    id,
    kind,
    ts: num(row.ts),
    lang: text(row.lang),
    speaker: SLUG.test(speaker) ? speaker : '',
    score: num(row.score),
    live: flag(row.live),
    dur: num(row.dur),
    text: text(row.text),
    audio: flag(row.audio),
    verdict: VERDICTS.includes(verdict) ? verdict : '',
    correction: text(row.correction),
    fixSpeaker: SLUG.test(fix) ? fix : '',
    note: text(row.note),
    applied: flag(row.applied),
  };
};

const live = (raw: unknown): EarLive => {
  const row = asObject(raw);
  const mode = text(row.mode) as EarLive['mode'];
  return {
    available: flag(row.available),
    mode: MODES.includes(mode) ? mode : 'auto',
    active: flag(row.active),
    reason: text(row.reason),
    interval: num(row.interval),
    decodeMs: num(row.decode_ms),
    load: num(row.load),
  };
};

const stats = (raw: unknown): EarStats => {
  const row = asObject(raw);
  return { total: num(row.total), pending: num(row.pending), wrong: num(row.wrong), audioMb: num(row.audio_mb) };
};

const person = (raw: unknown): EarPerson | null => {
  const row = asObject(raw);
  const slug = text(row.slug);
  return SLUG.test(slug) ? { slug, name: text(row.name, slug).slice(0, 80) } : null;
};

export const parseJournal = (raw: unknown): EarJournal => {
  const body = asObject(raw);
  return {
    items: asList(body.items).map(entry).filter((item): item is EarEntry => item !== null),
    stats: stats(body.stats),
    live: live(body.live),
    people: asList(body.people).map(person).filter((item): item is EarPerson => item !== null),
  };
};

export const sendFeedback = (id: string, input: FeedbackInput) =>
  sendJson(`/api/ear/journal/${encodeURIComponent(id)}/feedback`, 'POST', input);
export const deleteEntry = (id: string) => sendJson(`/api/ear/journal/${encodeURIComponent(id)}`, 'DELETE');
export const purgeJournal = () => sendJson('/api/ear/journal/purge', 'POST', {});

export const reviewsUrl = (limit = 10): string =>
  `/api/ear/reviews?limit=${Math.max(1, Math.min(30, limit))}`;

const parseMultiPass = (raw: unknown): DeepReviewMultiPass | null => {
  const row = asObject(raw);
  const methods = asList(row.methods).map((m) => text(m)).filter(Boolean);
  if (methods.length === 0) return null;
  return {
    methods,
    winner: text(row.winner),
    consensusText: text(row.consensus_text),
    consensusAgreement: num(row.consensus_agreement),
    neuralIsolator: flag(row.neural_isolator),
  };
};

const parseReviewItem = (raw: unknown): DeepReviewItem | null => {
  const row = asObject(raw);
  const id = text(row.id);
  if (!id) return null;
  const rawAgreement = row.agreement;
  return {
    id: id.slice(0, 32),
    source: text(row.source, 'main').slice(0, 30),
    agreement: typeof rawAgreement === 'number' && Number.isFinite(rawAgreement) ? rawAgreement : null,
    missed: num(row.missed),
    falseInstant: num(row.false_instant),
    tookS: num(row.took_s),
    tunedCount: asList(row.tuned).length,
    multipass: parseMultiPass(row.multipass),
  };
};

export const parseReviews = (raw: unknown): DeepReviewFeed => {
  const body = asObject(raw);
  const summary = asObject(body.summary);
  const rawAgr = summary.agreement;
  return {
    summary: {
      state: text(summary.state),
      reviewed: num(summary.reviewed),
      pending: num(summary.pending),
      agreement: typeof rawAgr === 'number' && Number.isFinite(rawAgr) ? rawAgr : null,
    },
    reviews: asList(body.reviews).map(parseReviewItem).filter((item): item is DeepReviewItem => item !== null),
  };
};

export const idiolectUrl = (): string => '/api/ear/idiolect';

const parseIdiolectEntry = (raw: unknown): IdiolectEntry | null => {
  const row = asObject(raw);
  const spoken = text(row.spoken);
  const canonical = text(row.canonical);
  if (!spoken || !canonical) return null;
  return {
    spoken: spoken.slice(0, 80),
    canonical: canonical.slice(0, 80),
    confirmations: num(row.confirmations),
    rejections: num(row.rejections),
    confidence: num(row.confidence),
    approved: flag(row.approved),
    active: flag(row.active),
    source: text(row.source, 'manual').slice(0, 24),
    updatedAt: num(row.updated_at),
  };
};

const parseIdiolectProfile = (raw: unknown): IdiolectProfile | null => {
  const row = asObject(raw);
  const slug = text(row.slug);
  if (!SLUG.test(slug)) return null;
  const p = asObject(row.prosody);
  const exp = row.expires_at;
  return {
    slug,
    isGuest: flag(row.is_guest),
    expiresAt: typeof exp === 'number' && Number.isFinite(exp) ? exp : null,
    prosody: {
      wordsPerSec: num(p.words_per_sec, 2.6),
      avgPauseS: num(p.avg_pause_s, 0.65),
      endSilenceS: num(p.end_silence_s, 0.65),
      samples: num(p.samples),
      dominantLang: text(p.dominant_lang),
    },
    entries: asList(row.entries).map(parseIdiolectEntry).filter((e): e is IdiolectEntry => e !== null),
  };
};

export const parseIdiolect = (raw: unknown): IdiolectFeed => {
  const body = asObject(raw);
  return {
    profiles: asList(body.profiles).map(parseIdiolectProfile).filter((p): p is IdiolectProfile => p !== null),
    people: asList(body.people).map(person).filter((p): p is EarPerson => p !== null),
  };
};

export const addIdiolectEntry = (slug: string, spoken: string, canonical: string) =>
  sendJson(`/api/ear/idiolect/${encodeURIComponent(slug)}/entry`, 'POST', { action: 'add', spoken, canonical });

export const approveIdiolectEntry = (slug: string, spoken: string) =>
  sendJson(`/api/ear/idiolect/${encodeURIComponent(slug)}/entry`, 'POST', { action: 'approve', spoken });

export const deleteIdiolectEntry = (slug: string, spoken: string) =>
  sendJson(`/api/ear/idiolect/${encodeURIComponent(slug)}/entry?spoken=${encodeURIComponent(spoken)}`, 'DELETE');

export const enrollmentScriptUrl = (lang: string): string =>
  `/api/ear/enrollment/script?lang=${encodeURIComponent(lang.slice(0, 5))}`;

const parseEnrollmentStep = (raw: unknown): EnrollmentStep | null => {
  const row = asObject(raw);
  const kind = text(row.kind);
  const value = text(row.text);
  if ((kind !== 'word' && kind !== 'phrase') || !value) return null;
  return { index: num(row.index), kind, text: value.slice(0, 160), lang: text(row.lang, 'it') };
};

export const parseEnrollmentScript = (raw: unknown): EnrollmentScript => {
  const body = asObject(raw);
  return {
    lang: text(body.lang, 'it'),
    assistant: text(body.assistant, 'Nuxiva'),
    steps: asList(body.steps).map(parseEnrollmentStep).filter((s): s is EnrollmentStep => s !== null),
  };
};

export const verifyEnrollmentStep = (slug: string, expected: string, heard: string, lang: string, durationS: number) =>
  sendJson('/api/ear/enrollment/verify', 'POST', { slug, expected, heard, lang, duration_s: durationS });

export const telemetryUrl = (): string => '/api/ear/telemetry';

const parseRoomTelemetry = (raw: unknown): RoomTelemetry | null => {
  const row = asObject(raw);
  const room = text(row.room);
  if (!room) return null;
  return {
    room: room.slice(0, 32),
    baselineSnrDb: num(row.baseline_snr_db),
    currentSnrDb: num(row.current_snr_db),
    agreementAvg: num(row.agreement_avg, 1),
    guardTriggers: num(row.guard_triggers),
    utterances: num(row.utterances),
    driftAlert: flag(row.drift_alert),
  };
};

export const parseTelemetry = (raw: unknown): TelemetrySnapshot => {
  const body = asObject(raw);
  return {
    rooms: asList(body.rooms).map(parseRoomTelemetry).filter((r): r is RoomTelemetry => r !== null),
    ecapaReady: flag(body.ecapa_ready),
    tseReady: flag(body.tse_ready),
    crdtEntries: num(body.crdt_entries),
  };
};

export const gdprErasePerson = (slug: string) =>
  sendJson(`/api/ear/gdpr/erase/${encodeURIComponent(slug)}`, 'POST', {});
