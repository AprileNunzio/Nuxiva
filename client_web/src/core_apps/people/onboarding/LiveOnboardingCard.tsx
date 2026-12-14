import React, { useCallback, useEffect, useState } from 'react';
import { CheckCircle2, PauseCircle, ShieldCheck, Sparkles, Undo2, XCircle } from 'lucide-react';
import { panelClass, usePeopleI18n } from '../scope';
import {
  abortOnboarding,
  fetchActiveOnboarding,
  sendOnboardingConsent,
  sendOnboardingPauseChat,
  undoOnboardingFact,
} from './api';
import type { OnboardingSnapshot } from './types';

interface LiveOnboardingCardProps {
  readonly onSync: () => void;
}

export const LiveOnboardingCard: React.FC<LiveOnboardingCardProps> = ({ onSync }) => {
  const { t } = usePeopleI18n();
  const [snap, setSnap] = useState<OnboardingSnapshot | null>(null);
  const [busy, setBusy] = useState(false);

  const poll = useCallback(async () => {
    const data = await fetchActiveOnboarding();
    setSnap(data);
  }, []);

  useEffect(() => {
    void poll();
    const timer = window.setInterval(() => {
      void poll();
    }, 3000);
    return () => window.clearInterval(timer);
  }, [poll]);

  if (!snap || !snap.active) {
    return null;
  }

  const bars = [
    { key: 'onboarding_face', value: snap.face_pct ?? 0 },
    { key: 'onboarding_traits', value: snap.traits_pct ?? 0 },
    { key: 'onboarding_voice', value: snap.voice_pct ?? 0 },
  ];
  const traits = Object.entries(snap.observed_traits ?? {});
  const facts = snap.learned_facts ?? [];
  const selfAnswered = snap.reasoning?.self_answered ?? [];

  const handleConsent = async (granted: boolean) => {
    setBusy(true);
    const updated = await sendOnboardingConsent(granted);
    setSnap(updated);
    onSync();
    setBusy(false);
  };

  const handlePause = async () => {
    setBusy(true);
    const updated = await sendOnboardingPauseChat(!(snap.chat_opt_out ?? false));
    setSnap(updated);
    setBusy(false);
  };

  const handleAbort = async () => {
    setBusy(true);
    await abortOnboarding();
    setSnap({ active: false });
    onSync();
    setBusy(false);
  };

  const handleUndo = async (factId: string) => {
    setBusy(true);
    const res = await undoOnboardingFact(factId);
    if (res?.snapshot) {
      setSnap(res.snapshot);
    }
    onSync();
    setBusy(false);
  };

  return (
    <section className={`${panelClass} flex flex-col gap-4 border border-primary/30`} aria-live="polite">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-2.5">
          <Sparkles className="h-5 w-5 text-primary" aria-hidden="true" />
          <div>
            <h2 className="text-base font-bold">
              {t('onboarding_title', { name: snap.target_name ?? '' })}
            </h2>
            <p className="text-xs text-muted-foreground">
              {t(`onboarding_phase_${snap.phase ?? 'active'}`)}
              {snap.policy ? ` · ${snap.policy.role} / ${snap.policy.authorization}` : ''}
            </p>
          </div>
        </div>
        <div className="flex flex-wrap gap-2">
          {!snap.consent_granted && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void handleConsent(true)}
              className="inline-flex items-center gap-1.5 rounded-full bg-primary px-3 py-1.5 text-xs font-semibold text-on-primary"
            >
              <CheckCircle2 className="h-3.5 w-3.5" aria-hidden="true" />
              {t('onboarding_grant_consent')}
            </button>
          )}
          {snap.consent_granted && (
            <button
              type="button"
              disabled={busy}
              onClick={() => void handlePause()}
              className="inline-flex items-center gap-1.5 rounded-full bg-secondary-container px-3 py-1.5 text-xs font-semibold text-on-secondary-container"
            >
              <PauseCircle className="h-3.5 w-3.5" aria-hidden="true" />
              {snap.chat_opt_out ? t('onboarding_resume_chat') : t('onboarding_pause_chat')}
            </button>
          )}
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleAbort()}
            className="inline-flex items-center gap-1.5 rounded-full bg-error-container px-3 py-1.5 text-xs font-semibold text-on-error-container"
          >
            <XCircle className="h-3.5 w-3.5" aria-hidden="true" />
            {t('onboarding_abort')}
          </button>
        </div>
      </div>

      <div className="grid grid-cols-1 gap-3 cq-sm:grid-cols-3">
        {bars.map((bar) => (
          <div key={bar.key} className="rounded-xl bg-surface-container-high p-3">
            <div className="flex items-center justify-between text-xs font-medium">
              <span>{t(bar.key)}</span>
              <span className="tabular-nums">{bar.value}%</span>
            </div>
            <div className="mt-2 h-2 w-full overflow-hidden rounded-full bg-surface-container-highest">
              <div className="h-full rounded-full bg-primary transition-all" style={{ width: `${bar.value}%` }} />
            </div>
          </div>
        ))}
      </div>

      {traits.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5">
          <span className="inline-flex items-center gap-1 text-xs font-semibold text-muted-foreground">
            <ShieldCheck className="h-3.5 w-3.5" aria-hidden="true" />
            {t('onboarding_visual_traits')}
          </span>
          {traits.map(([k, v]) => (
            <span key={k} className="rounded-full bg-surface-container-high px-2.5 py-0.5 text-xs">
              {k}: {String(v)}
            </span>
          ))}
        </div>
      )}

      {selfAnswered.length > 0 && (
        <div className="flex flex-wrap items-center gap-1.5 text-xs text-muted-foreground">
          <span className="font-semibold">{t('onboarding_self_answered')}</span>
          {selfAnswered.slice(0, 6).map((item) => (
            <span key={item} className="rounded-full bg-surface-container px-2 py-0.5">
              {item}
            </span>
          ))}
        </div>
      )}

      {facts.length > 0 && (
        <div className="flex flex-col gap-1.5">
          <p className="text-xs font-semibold text-muted-foreground">{t('onboarding_synced_facts')}</p>
          <ul className="flex flex-col gap-1.5">
            {facts.slice(0, 8).map((fact) => (
              <li key={fact.id} className="flex items-center justify-between gap-2 rounded-lg bg-surface-container-high px-3 py-1.5 text-xs">
                <span>
                  <strong>{fact.field}</strong>: {fact.value}
                </span>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => void handleUndo(fact.id)}
                  className="inline-flex items-center gap-1 rounded-full bg-surface-container px-2 py-0.5 text-[11px] font-medium"
                >
                  <Undo2 className="h-3 w-3" aria-hidden="true" />
                  {t('onboarding_undo')}
                </button>
              </li>
            ))}
          </ul>
        </div>
      )}
    </section>
  );
};
