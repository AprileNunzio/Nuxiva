import React, { useCallback, useEffect, useRef, useState } from 'react';
import { AlertCircle, Bot, CheckCircle2, Download, Loader2, Search, ShieldCheck, Trash2 } from 'lucide-react';
import { fetchStoreApps, fetchStoreAppsHistory, runStoreApp } from '../api';
import { StoreApp, StoreAppsHistory, StoreAppsResponse } from '../types';

interface OpenSourceAppsViewProps {
  t: (key: string, params?: Record<string, any>) => string;
  locale: string;
}

const PAGE = 48;
const POLL_MS = 4000;

export const OpenSourceAppsView: React.FC<OpenSourceAppsViewProps> = ({ t, locale }) => {
  const [data, setData] = useState<StoreAppsResponse | null>(null);
  const [apps, setApps] = useState<StoreApp[]>([]);
  const [query, setQuery] = useState('');
  const [category, setCategory] = useState('');
  const [installedOnly, setInstalledOnly] = useState(false);
  const [offset, setOffset] = useState(0);
  const [confirmId, setConfirmId] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [history, setHistory] = useState<StoreAppsHistory | null>(null);
  const [showHistory, setShowHistory] = useState(false);
  const stamp = useRef(0);

  const load = useCallback(
    async (reset: boolean) => {
      const mine = ++stamp.current;
      const from = reset ? 0 : offset;
      try {
        const res = await fetchStoreApps({ query, category, state: installedOnly ? 'installed' : '', offset: from, limit: PAGE });
        if (mine !== stamp.current) return;
        setData(res);
        setApps(prev => (reset || from === 0 ? res.apps : [...prev, ...res.apps]));
      } catch {
        if (mine === stamp.current) setError(t('apps_error'));
      }
    },
    [query, category, installedOnly, offset, t]
  );

  useEffect(() => {
    setOffset(0);
    const id = window.setTimeout(() => load(true), 200);
    return () => window.clearTimeout(id);
  }, [query, category, installedOnly]);

  useEffect(() => {
    if (offset > 0) load(false);
  }, [offset]);

  const busy = apps.some(a => a.state === 'installing' || a.state === 'removing');
  useEffect(() => {
    if (!busy) return;
    const id = window.setInterval(() => load(true), POLL_MS);
    return () => window.clearInterval(id);
  }, [busy, load]);

  const act = async (app: StoreApp, op: 'install' | 'uninstall', approved: boolean) => {
    setError(null);
    try {
      const res = await runStoreApp(app.id, op, approved);
      if (res.status === 'needs_confirmation') {
        setConfirmId(app.id);
        return;
      }
      setConfirmId(null);
      await load(true);
    } catch (err: any) {
      setError(err.message || t('apps_error'));
    }
  };

  const toggleHistory = async () => {
    setShowHistory(v => !v);
    if (!showHistory) setHistory(await fetchStoreAppsHistory().catch(() => null));
  };

  const lang = (locale || 'en').slice(0, 2);
  const categories = data ? Object.entries(data.categories) : [];

  return (
    <div className="flex flex-col flex-1 min-h-0">
      <div className="px-6 py-3 flex flex-wrap items-center gap-3 border-b border-[var(--md-sys-color-outline-variant)] shrink-0">
        <div className="flex items-center gap-2 flex-1 min-w-[14rem] rounded-xl border border-[var(--md-sys-color-outline-variant)] bg-[var(--md-sys-color-surface-container)] px-3 py-1.5">
          <Search className="w-4 h-4 shrink-0 text-[var(--md-sys-color-on-surface-variant)]" />
          <input
            value={query}
            maxLength={80}
            onChange={e => setQuery(e.target.value)}
            placeholder={t('apps_search')}
            className="flex-1 bg-transparent border-0 outline-none text-xs text-[var(--md-sys-color-on-surface)] select-text"
          />
        </div>
        <label className="flex items-center gap-1.5 text-xs font-semibold cursor-pointer">
          <input type="checkbox" checked={installedOnly} onChange={e => setInstalledOnly(e.target.checked)} />
          {t('apps_installed_only')}
        </label>
        {data && (
          <span className="text-xs text-[var(--md-sys-color-on-surface-variant)]">
            {t('apps_total', { count: data.total })} · {t('apps_installed_count', { count: data.installed_count })}
          </span>
        )}
        <button type="button" onClick={toggleHistory} className="os-btn os-btn-secondary py-1.5 px-3 text-xs">
          <ShieldCheck className="w-3.5 h-3.5" />
          <span>{t('apps_history')}</span>
        </button>
      </div>

      <div className="px-6 py-2 flex gap-2 overflow-x-auto shrink-0 text-xs">
        <button
          type="button"
          onClick={() => setCategory('')}
          className={`px-3 py-1 rounded-full border whitespace-nowrap ${category === '' ? 'bg-[var(--md-sys-color-primary)] text-white border-transparent' : 'border-[var(--md-sys-color-outline-variant)]'}`}
        >
          {t('apps_all')}
        </button>
        {categories.map(([id, c]) => (
          <button
            key={id}
            type="button"
            onClick={() => setCategory(id)}
            className={`px-3 py-1 rounded-full border whitespace-nowrap ${category === id ? 'bg-[var(--md-sys-color-primary)] text-white border-transparent' : 'border-[var(--md-sys-color-outline-variant)]'}`}
          >
            {c.names[lang] || c.names.en || id} · {c.count}
          </button>
        ))}
      </div>

      <p className="px-6 pb-1 text-[11px] text-[var(--md-sys-color-on-surface-variant)] flex items-center gap-1.5">
        <Bot className="w-3.5 h-3.5" />
        {t('apps_synced')}
      </p>

      {error && (
        <div className="mx-6 mt-2 flex items-center gap-2 rounded-xl bg-error-container p-2.5 text-xs text-on-error-container">
          <AlertCircle className="w-4 h-4 shrink-0" />
          <span>{error}</span>
        </div>
      )}

      {showHistory && history && (
        <div className="mx-6 mt-2 rounded-xl border border-[var(--md-sys-color-outline-variant)] p-3 text-xs max-h-40 overflow-y-auto select-text">
          <div className="font-bold mb-1">{history.intact ? t('apps_history_ok') : t('apps_history_bad')}</div>
          {history.entries
            .slice()
            .reverse()
            .map((h, i) => (
              <div key={i} className="font-mono text-[11px] text-[var(--md-sys-color-on-surface-variant)]">
                {new Date(h.ts * 1000).toLocaleString(locale)} · {h.actor} · {h.op} · {h.app} · {h.result}
              </div>
            ))}
        </div>
      )}

      <div className="flex-1 overflow-y-auto p-6 os-tiles [--tile-min:17rem] [--tile-gap:1.125rem] auto-rows-max">
        {apps.map(app => {
          const working = app.state === 'installing' || app.state === 'removing';
          return (
            <div key={app.id} className="rounded-2xl border border-[var(--md-sys-color-outline-variant)] bg-[var(--md-sys-color-surface-container)] p-4 flex flex-col gap-2">
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <div className="font-bold text-sm truncate">{app.name}</div>
                  <div className="text-[10px] font-mono text-[var(--md-sys-color-on-surface-variant)]">
                    {app.license} · {app.disk_mb} MB
                  </div>
                </div>
                {app.installed && <CheckCircle2 className="w-4 h-4 shrink-0 text-emerald-400" aria-label={t('apps_installed')} />}
              </div>
              <p className="text-xs text-[var(--md-sys-color-on-surface-variant)] leading-snug flex-1">{app.summary}</p>
              {app.scriptable && (
                <span className="text-[10px] font-semibold text-blue-400 flex items-center gap-1">
                  <Bot className="w-3 h-3" />
                  {t('apps_scriptable')}
                </span>
              )}
              {confirmId === app.id ? (
                <div className="flex flex-col gap-1.5">
                  <span className="text-[11px] font-semibold">{t('apps_confirm_heavy', { mb: app.disk_mb })}</span>
                  <div className="flex gap-2">
                    <button type="button" onClick={() => act(app, 'install', true)} className="os-btn os-btn-primary py-1 px-3 text-xs">
                      {t('apps_confirm')}
                    </button>
                    <button type="button" onClick={() => setConfirmId(null)} className="os-btn os-btn-secondary py-1 px-3 text-xs">
                      {t('apps_cancel')}
                    </button>
                  </div>
                </div>
              ) : working ? (
                <div className="flex items-center gap-2 text-xs font-semibold">
                  <Loader2 className="w-4 h-4 animate-spin" />
                  {app.state === 'installing' ? t('apps_installing') : t('apps_removing')}
                </div>
              ) : app.installed ? (
                <button type="button" onClick={() => act(app, 'uninstall', true)} className="os-btn os-btn-secondary py-1.5 px-3 text-xs self-start">
                  <Trash2 className="w-3.5 h-3.5" />
                  <span>{t('apps_remove')}</span>
                </button>
              ) : (
                <button type="button" onClick={() => act(app, 'install', false)} className="os-btn os-btn-primary py-1.5 px-3 text-xs self-start">
                  <Download className="w-3.5 h-3.5" />
                  <span>{t('apps_install')}</span>
                </button>
              )}
            </div>
          );
        })}
        {data && apps.length === 0 && <p className="text-sm text-[var(--md-sys-color-on-surface-variant)]">{t('apps_empty')}</p>}
        {data && apps.length < data.total && (
          <button type="button" onClick={() => setOffset(apps.length)} className="os-btn os-btn-secondary py-2 px-4 text-xs self-start">
            {t('apps_more')}
          </button>
        )}
      </div>
    </div>
  );
};
