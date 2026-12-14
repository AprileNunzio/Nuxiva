import React, { useEffect, useState } from 'react';
import { CheckCircle2, Mic, RotateCcw } from 'lucide-react';
import { Btn } from '../../shared/kit';
import { verifyEnrollmentStep } from '../api';
import { EarPerson, EnrollmentScript } from '../types';

interface Props {
  readonly script: EnrollmentScript | null;
  readonly people: readonly EarPerson[];
  readonly busy: boolean;
  readonly lang: string;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly run: (task: () => Promise<unknown>, code: string) => Promise<unknown>;
  readonly onCertified: () => void;
}

export const GuidedEnrollmentPanel: React.FC<Props> = ({ script, people, busy, lang, t, run, onCertified }) => {
  const [slug, setSlug] = useState(people[0]?.slug ?? '');
  const [stepIdx, setStepIdx] = useState(0);
  const [heard, setHeard] = useState('');
  const [listening, setListening] = useState(false);
  const [statusKey, setStatusKey] = useState('');
  const [completed, setCompleted] = useState(false);

  const selectedSlug = slug || people[0]?.slug || '';
  const steps = script?.steps ?? [];
  const current = steps[stepIdx] ?? null;

  useEffect(() => {
    setStepIdx(0);
    setCompleted(false);
    setStatusKey('');
  }, [selectedSlug, script?.lang]);

  const resetWizard = () => {
    setStepIdx(0);
    setHeard('');
    setCompleted(false);
    setStatusKey('');
  };

  const submitStep = async (spokenText: string, durationS: number) => {
    if (!selectedSlug || !current || !spokenText.trim()) return;
    const res = (await run(
      () => verifyEnrollmentStep(selectedSlug, current.text, spokenText.trim(), current.lang || lang, durationS),
      'enroll_verify_failed',
    )) as { ok?: boolean; verdict?: { reason?: string } } | null;
    if (res && res.ok) {
      setHeard('');
      setStatusKey('enroll_step_ok');
      if (stepIdx + 1 >= steps.length) {
        setCompleted(true);
        onCertified();
      } else {
        setStepIdx((prev) => prev + 1);
      }
      return;
    }
    setStatusKey(`enroll_reason_${res?.verdict?.reason || 'mismatch'}`);
  };

  interface BrowserSpeechEvent {
    results: ArrayLike<ArrayLike<{ transcript?: string }>>;
  }
  interface BrowserSpeechRec {
    lang: string;
    interimResults: boolean;
    maxAlternatives: number;
    onresult: ((ev: BrowserSpeechEvent) => void) | null;
    onerror: (() => void) | null;
    onend: (() => void) | null;
    start: () => void;
  }

  const captureBrowserVoice = () => {
    const win = window as unknown as {
      SpeechRecognition?: new () => BrowserSpeechRec;
      webkitSpeechRecognition?: new () => BrowserSpeechRec;
    };
    const Ctor = win.SpeechRecognition ?? win.webkitSpeechRecognition;
    if (!Ctor || !current) {
      setStatusKey('enroll_browser_unsupported');
      return;
    }
    const rec = new Ctor();
    const startedAt = Date.now();
    rec.lang = current.lang === 'en' ? 'en-US' : current.lang === 'es' ? 'es-ES' : current.lang === 'fr' ? 'fr-FR' : 'it-IT';
    rec.interimResults = false;
    rec.maxAlternatives = 1;
    setListening(true);
    setStatusKey('enroll_listening');
    rec.onresult = (ev: BrowserSpeechEvent) => {
      const transcript = ev.results[0]?.[0]?.transcript ?? '';
      setListening(false);
      setHeard(transcript);
      void submitStep(transcript, Math.max(0.6, (Date.now() - startedAt) / 1000));
    };
    rec.onerror = () => {
      setListening(false);
      setStatusKey('enroll_reason_no_speech');
    };
    rec.onend = () => setListening(false);
    rec.start();
  };

  if (!script || steps.length === 0) {
    return <p className="text-xs text-slate-500">{t('enroll_unavailable')}</p>;
  }

  return (
    <div className="grid gap-3">
      <p className="text-xs text-slate-500">{t('enroll_desc')}</p>

      <div className="grid grid-cols-1 gap-2 cq-sm:grid-cols-2">
        <select
          value={selectedSlug}
          onChange={(e) => setSlug(e.target.value)}
          aria-label={t('idiolect_person')}
          className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800"
        >
          {people.map((p) => (
            <option key={p.slug} value={p.slug}>{p.name}</option>
          ))}
        </select>
        <div className="flex items-center justify-between rounded-lg border border-slate-200 bg-slate-50 px-3 py-1.5 text-xs text-slate-700">
          <span>{t('enroll_progress', { current: Math.min(stepIdx + 1, steps.length), total: steps.length })}</span>
          <button type="button" onClick={resetWizard} className="inline-flex items-center gap-1 text-[11px] text-slate-500 hover:text-slate-800">
            <RotateCcw className="h-3 w-3" aria-hidden="true" />
            {t('enroll_restart')}
          </button>
        </div>
      </div>

      {completed ? (
        <div className="flex items-center gap-2 rounded-lg border border-emerald-200 bg-emerald-50 px-3 py-2.5 text-xs font-medium text-emerald-800">
          <CheckCircle2 className="h-4 w-4 shrink-0" aria-hidden="true" />
          <span>{t('enroll_certified_done')}</span>
        </div>
      ) : current ? (
        <div className="rounded-xl border border-indigo-200/80 bg-indigo-50/40 p-4">
          <div className="text-[11px] font-medium uppercase tracking-wide text-indigo-700">
            {current.kind === 'word' ? t('enroll_read_word') : t('enroll_read_phrase')}
          </div>
          <div className="mt-1.5 text-base font-semibold text-slate-900">«{current.text}»</div>

          <div className="mt-3 grid grid-cols-1 gap-2 cq-sm:grid-cols-3">
            <Btn tone="emerald" busy={busy || listening} disabled={!selectedSlug} onClick={captureBrowserVoice}>
              <Mic className="h-3.5 w-3.5" aria-hidden="true" />
              {t(listening ? 'enroll_listening' : 'enroll_speak_now')}
            </Btn>
            <input
              type="text"
              value={heard}
              maxLength={160}
              onChange={(e) => setHeard(e.target.value)}
              placeholder={t('enroll_manual_placeholder')}
              className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800"
            />
            <Btn tone="slate" busy={busy} disabled={!selectedSlug || !heard.trim()} onClick={() => void submitStep(heard, 1.8)}>
              {t('enroll_verify_btn')}
            </Btn>
          </div>
          {statusKey ? <p className="mt-2 text-xs text-slate-600">{t(statusKey)}</p> : null}
        </div>
      ) : null}
    </div>
  );
};
