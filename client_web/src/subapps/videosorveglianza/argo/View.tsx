import React, { useCallback, useEffect, useState } from 'react';
import { Cpu, RefreshCw } from 'lucide-react';
import { useScopedI18n } from '../../../shared/i18n/useScopedI18n';
import { Live } from './Live';
import { Telegram } from './Telegram';
import { fetchEvents, fetchSettings, fetchStatus, saveSettings } from './api';
import { LANGUAGES, MODES } from './types';
import type { ArgoEvent, ArgoSettings, ArgoStatus, SettingsPatch } from './types';

const REFRESH_MS = 15_000;
const EVENTS = 20;

export function View() {
  const { t } = useScopedI18n('subapps/videosorveglianza/argo');
  const [status, setStatus] = useState<ArgoStatus | null>(null);
  const [settings, setSettings] = useState<ArgoSettings | null>(null);
  const [events, setEvents] = useState<ArgoEvent[]>([]);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState(false);
  const [liveCamera, setLiveCamera] = useState<string | null>(null);

  const tr = (prefix: string, key: string) => {
    const full = `${prefix}_${key}`;
    const text = t(full);
    return text === full ? key : text;
  };

  const load = useCallback(async () => {
    const [s, c, e] = await Promise.all([fetchStatus(), fetchSettings(), fetchEvents(EVENTS)]);
    setStatus(s);
    setSettings(c);
    setEvents(e);
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  const update = async (patch: SettingsPatch) => {
    setSaving(true);
    const next = await saveSettings(patch);
    setFailed(next === null);
    if (next) setSettings(next);
    setSaving(false);
  };

  const fieldClass = 'rounded-xl border border-outline-variant/60 bg-surface-container px-3 py-2 text-sm';

  return (
    <div className="flex h-full flex-col gap-4 overflow-y-auto bg-surface p-4 text-on-surface cq-sm:p-6">
      <header className="flex items-center justify-between gap-2 border-b border-outline-variant/40 pb-3">
        <div className="flex items-center gap-2">
          <Cpu className="h-5 w-5 text-primary" />
          <h1 className="text-lg font-bold">{t('title')}</h1>
        </div>
        <button type="button" onClick={() => void load()} aria-label={t('refresh')} className="rounded-lg p-2 hover:bg-surface-container">
          <RefreshCw className="h-4 w-4" />
        </button>
      </header>

      {status && !status.installed && <p className="text-sm text-error">{t('not_installed')}</p>}
      {status?.installed && (
        <p className="text-sm text-on-surface-variant">{status.running ? t('state_running') : t('state_stopped')}</p>
      )}
      {failed && <p role="alert" className="text-sm text-error">{t('save_failed')}</p>}

      {settings && (
        <section className="flex flex-col gap-3 rounded-2xl border border-outline-variant/60 bg-surface-container p-4">
          <h2 className="text-sm font-bold">{t('settings')}</h2>
          <label className="flex flex-col gap-1 text-xs">
            <span>{t('mode')}</span>
            <select
              className={fieldClass}
              disabled={saving}
              value={settings.mode}
              onChange={(e) => void update({ mode: e.target.value as (typeof MODES)[number] })}
            >
              {MODES.map((m) => (
                <option key={m} value={m}>{tr('mode', m)}</option>
              ))}
            </select>
            <span className="text-outline">{t('mode_hint')}</span>
          </label>
          <label className="flex flex-col gap-1 text-xs">
            <span>{t('language')}</span>
            <select className={fieldClass} disabled={saving} value={settings.language} onChange={(e) => void update({ language: e.target.value })}>
              {LANGUAGES.map((l) => (
                <option key={l} value={l}>{l.toUpperCase()}</option>
              ))}
            </select>
          </label>
          {([
            ['biometrics', settings.biometrics, 'biometrics'],
            ['mqtt', settings.integration.mqtt, 'mqtt'],
            ['nuxiva_integration', settings.integration.nuxiva, 'integration'],
          ] as const).map(([key, value, label]) => (
            <label key={key} className="flex items-center justify-between gap-3 text-sm">
              <span>
                {t(label)}
                <span className="block text-xs text-outline">{t(`${label}_hint`)}</span>
              </span>
              <input
                type="checkbox"
                className="h-5 w-5 accent-primary"
                disabled={saving}
                checked={value}
                onChange={(e) => void update({ [key]: e.target.checked } as SettingsPatch)}
              />
            </label>
          ))}
        </section>
      )}

      {settings && <Telegram settings={settings} disabled={saving} onSave={update} />}

      {status?.profile && (
        <section className="flex flex-col gap-2">
          <h2 className="text-sm font-bold">{t('profile')}</h2>
          {status.profile.warnings.map((w) => (
            <p key={w} className="text-xs text-error">{tr('warning', w)}</p>
          ))}
          <ul className="grid grid-cols-1 gap-2 cq-lg:grid-cols-2">
            {status.profile.plans.map((p) => (
              <li key={p.id} className="rounded-xl border border-outline-variant/60 bg-surface-container p-3 text-xs">
                <div className="flex items-center justify-between gap-2">
                  <span className="font-bold">{p.id}</span>
                  <button type="button" onClick={() => setLiveCamera(p.id)} className="rounded-lg px-2 py-1 font-semibold text-primary hover:bg-surface-container-high">
                    {t('live')}
                  </button>
                </div>
                <div>{p.analysis ? t('analysis_on', { fps: p.analysis_fps }) : t('analysis_off')}</div>
                <div className="text-outline">{tr('reason', p.reason)}</div>
                <div className="text-outline">{t('events_count', { count: status.events[p.id] ?? 0 })}</div>
              </li>
            ))}
          </ul>
        </section>
      )}

      {liveCamera && <Live camera={liveCamera} onClose={() => setLiveCamera(null)} />}

      <section className="flex flex-col gap-2">
        <h2 className="text-sm font-bold">{t('recent')}</h2>
        {events.length === 0 && <p className="text-xs text-outline">{t('no_events')}</p>}
        <ul className="flex flex-col gap-1">
          {events.map((e) => (
            <li key={e.id} className="flex items-center justify-between gap-2 rounded-lg bg-surface-container px-3 py-2 text-xs">
              <span className="font-semibold">{tr('label', e.label)}</span>
              <span className="text-outline">{e.camera}</span>
              <time dateTime={new Date(e.start_ms).toISOString()}>{new Date(e.start_ms).toLocaleString()}</time>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
