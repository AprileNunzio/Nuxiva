import React, { useState } from 'react';
import { Check, Plus, Trash2 } from 'lucide-react';
import { Btn } from '../../shared/kit';
import { addIdiolectEntry, approveIdiolectEntry, deleteIdiolectEntry } from '../api';
import { EarPerson, IdiolectFeed } from '../types';

interface Props {
  readonly feed: IdiolectFeed | null;
  readonly people: readonly EarPerson[];
  readonly busy: boolean;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
  readonly run: (task: () => Promise<unknown>, code: string) => Promise<unknown>;
  readonly onChanged: () => void;
}

export const IdiolectPanel: React.FC<Props> = ({ feed, people, busy, t, run, onChanged }) => {
  const [slug, setSlug] = useState(people[0]?.slug ?? '');
  const [spoken, setSpoken] = useState('');
  const [canonical, setCanonical] = useState('');

  const selectedSlug = slug || people[0]?.slug || '';
  const nameOf = (id: string) => people.find((p) => p.slug === id)?.name ?? id;

  const submit = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!selectedSlug || !spoken.trim() || !canonical.trim()) return;
    await run(() => addIdiolectEntry(selectedSlug, spoken.trim(), canonical.trim()), 'idiolect_save_failed');
    setSpoken('');
    setCanonical('');
    onChanged();
  };

  const approve = async (targetSlug: string, targetSpoken: string) => {
    await run(() => approveIdiolectEntry(targetSlug, targetSpoken), 'idiolect_save_failed');
    onChanged();
  };

  const remove = async (targetSlug: string, targetSpoken: string) => {
    await run(() => deleteIdiolectEntry(targetSlug, targetSpoken), 'idiolect_save_failed');
    onChanged();
  };

  return (
    <div className="grid gap-3">
      <p className="text-xs text-slate-500">{t('idiolect_desc')}</p>

      {people.length > 0 ? (
        <form onSubmit={(e) => void submit(e)} className="grid grid-cols-1 gap-2 cq-md:grid-cols-4">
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
          <input
            type="text"
            value={spoken}
            maxLength={80}
            onChange={(e) => setSpoken(e.target.value)}
            placeholder={t('idiolect_spoken_placeholder')}
            className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800"
          />
          <input
            type="text"
            value={canonical}
            maxLength={80}
            onChange={(e) => setCanonical(e.target.value)}
            placeholder={t('idiolect_canonical_placeholder')}
            className="rounded-lg border border-slate-200 bg-white px-2.5 py-1.5 text-xs text-slate-800"
          />
          <Btn tone="emerald" busy={busy} disabled={!selectedSlug || !spoken.trim() || !canonical.trim()} type="submit">
            <Plus className="h-3.5 w-3.5" aria-hidden="true" />
            {t('idiolect_add')}
          </Btn>
        </form>
      ) : null}

      {!feed || feed.profiles.length === 0 ? (
        <p className="text-xs text-slate-500">{t('idiolect_empty')}</p>
      ) : (
        <div className="grid grid-cols-1 gap-3 cq-lg:grid-cols-2">
          {feed.profiles.map((profile) => (
            <div key={profile.slug} className="rounded-lg border border-slate-200/80 bg-white p-3 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex items-center gap-2 font-semibold text-slate-800">
                  <span>{nameOf(profile.slug)}</span>
                  {profile.isGuest ? (
                    <span className="rounded-full bg-amber-100 px-2 py-0.5 text-[10px] font-medium text-amber-800">
                      {t('idiolect_guest_badge')}
                    </span>
                  ) : null}
                </div>
                <span className="text-[11px] text-slate-500">
                  {t('idiolect_cadence', {
                    wps: profile.prosody.wordsPerSec.toFixed(1),
                    sil: profile.prosody.endSilenceS.toFixed(2),
                  })}
                </span>
              </div>

              {profile.entries.length === 0 ? (
                <p className="mt-2 text-[11px] text-slate-400">{t('idiolect_no_entries')}</p>
              ) : (
                <div className="mt-2 grid gap-1.5">
                  {profile.entries.slice(0, 12).map((entry) => (
                    <div
                      key={`${profile.slug}-${entry.spoken}`}
                      className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-slate-100 bg-slate-50/80 px-2.5 py-1.5"
                    >
                      <div className="min-w-0 flex-1">
                        <span className="font-medium text-slate-700">{entry.spoken}</span>
                        <span className="mx-1.5 text-slate-400">→</span>
                        <span className="font-semibold text-emerald-700">{entry.canonical}</span>
                        <span className="ml-2 text-[10px] text-slate-500">
                          {Math.round(entry.confidence * 100)}% · {entry.confirmations}×
                        </span>
                      </div>
                      <div className="flex items-center gap-1">
                        {!entry.active ? (
                          <button
                            type="button"
                            disabled={busy}
                            onClick={() => void approve(profile.slug, entry.spoken)}
                            title={t('idiolect_approve')}
                            className="rounded bg-emerald-100 p-1 text-emerald-700 hover:bg-emerald-200"
                          >
                            <Check className="h-3 w-3" aria-hidden="true" />
                          </button>
                        ) : null}
                        <button
                          type="button"
                          disabled={busy}
                          onClick={() => void remove(profile.slug, entry.spoken)}
                          title={t('idiolect_remove')}
                          className="rounded bg-rose-100 p-1 text-rose-700 hover:bg-rose-200"
                        >
                          <Trash2 className="h-3 w-3" aria-hidden="true" />
                        </button>
                      </div>
                    </div>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
};
