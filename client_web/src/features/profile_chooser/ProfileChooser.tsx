import React, { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { Loader2, Rocket } from 'lucide-react';
import { reportError } from '../../shared/errors/errorBus';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { applyProfile, fetchProfileState } from './api';
import { markDismissed, shouldOffer, wasDismissed } from './dismissal';
import { ProfileCard } from './ProfileCard';
import { SignalsPanel } from './SignalsPanel';
import { ProfileId, ProfileState } from './types';

export const ProfileChooser: React.FC = () => {
  const { t } = useScopedI18n('features/profile_chooser');
  const [state, setState] = useState<ProfileState | null>(null);
  const [choice, setChoice] = useState<ProfileId>('light');
  const [pending, setPending] = useState(false);
  const [failed, setFailed] = useState(false);
  const [closed, setClosed] = useState(false);
  const primary = useRef<HTMLButtonElement>(null);

  useEffect(() => {
    if (wasDismissed()) return undefined;
    const controller = new AbortController();
    fetchProfileState()
      .then((found) => {
        if (controller.signal.aborted || !shouldOffer(found.chosen, false)) return;
        setState(found);
        setChoice(found.recommendation.profile);
      })
      .catch((cause: unknown) => reportError('profile_state_unavailable', cause));
    return () => controller.abort();
  }, []);

  const dismiss = useCallback(() => {
    markDismissed();
    setClosed(true);
  }, []);

  useEffect(() => {
    if (!state || closed) return undefined;
    primary.current?.focus();
    const onKey = (event: KeyboardEvent) => event.key === 'Escape' && !pending && dismiss();
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [state, closed, pending, dismiss]);

  const lightFeatures = useMemo(() => (state ? state.features.filter((row) => row.light) : []), [state]);

  const confirm = async () => {
    setPending(true);
    setFailed(false);
    try {
      await applyProfile(choice);
      setClosed(true);
    } catch (cause) {
      reportError('profile_apply_failed', cause);
      setFailed(true);
    } finally {
      setPending(false);
    }
  };

  if (!state || closed) return null;
  return (
    <div className="fixed inset-0 z-[80] flex items-end justify-center bg-slate-950/70 p-0 backdrop-blur-md sm:items-center sm:p-6">
      <div
        role="dialog"
        aria-modal="true"
        aria-labelledby="profile-chooser-title"
        aria-describedby="profile-chooser-body"
        style={{ containerType: 'inline-size' }}
        className="flex max-h-[100dvh] w-full max-w-3xl flex-col overflow-hidden rounded-t-3xl border border-white/10 bg-gradient-to-br from-slate-900 via-slate-900 to-indigo-950 shadow-2xl shadow-sky-900/30 sm:max-h-[92dvh] sm:rounded-3xl"
      >
        <header className="flex items-start gap-4 border-b border-white/10 p-5 sm:p-6">
          <span className="flex h-12 w-12 shrink-0 items-center justify-center rounded-2xl bg-gradient-to-br from-cyan-400 to-violet-500 text-slate-950">
            <Rocket className="h-6 w-6" aria-hidden="true" />
          </span>
          <div>
            <h2 id="profile-chooser-title" className="text-xl font-bold tracking-tight text-white sm:text-2xl">
              {t('title')}
            </h2>
            <p id="profile-chooser-body" className="mt-1 text-sm leading-relaxed text-slate-300">
              {t('body')}
            </p>
          </div>
        </header>
        <div className="space-y-4 overflow-y-auto p-5 sm:p-6">
          <SignalsPanel signals={state.signals} recommendation={state.recommendation} t={t} />
          <div role="radiogroup" aria-label={t('choose_label')} className="grid gap-3 cq-md:grid-cols-2">
            <ProfileCard id="light" selected={choice === 'light'} recommended={state.recommendation.profile === 'light'}
              features={lightFeatures} onSelect={setChoice} t={t} />
            <ProfileCard id="full" selected={choice === 'full'} recommended={state.recommendation.profile === 'full'}
              features={state.features} onSelect={setChoice} t={t} />
          </div>
          <p className="text-xs text-slate-400">{t('reversible')}</p>
          {failed && (
            <p role="alert" className="rounded-xl border border-rose-400/40 bg-rose-500/10 p-3 text-sm text-rose-200">
              {t('apply_failed')}
            </p>
          )}
        </div>
        <footer className="flex flex-col-reverse gap-2 border-t border-white/10 p-5 sm:flex-row sm:justify-end sm:p-6">
          <button
            type="button"
            onClick={dismiss}
            disabled={pending}
            className="rounded-xl px-4 py-2.5 text-sm font-medium text-slate-300 hover:bg-white/5 focus:outline-none focus-visible:ring-2 focus-visible:ring-sky-300 disabled:opacity-50"
          >
            {t('later')}
          </button>
          <button
            ref={primary}
            type="button"
            onClick={confirm}
            disabled={pending}
            className="inline-flex items-center justify-center gap-2 rounded-xl bg-gradient-to-r from-cyan-400 to-violet-500 px-5 py-2.5 text-sm font-semibold text-slate-950 shadow-lg shadow-sky-500/20 hover:brightness-110 focus:outline-none focus-visible:ring-2 focus-visible:ring-white disabled:opacity-60"
          >
            {pending && <Loader2 className="h-4 w-4 animate-spin" aria-hidden="true" />}
            {t('apply', { profile: t(`profile_${choice}_title`) })}
          </button>
        </footer>
      </div>
    </div>
  );
};
