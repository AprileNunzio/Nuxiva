import React, { useCallback, useEffect, useState } from 'react';
import { BrainCircuit, Plus, ThumbsDown, ThumbsUp, Trash2 } from 'lucide-react';

interface SynapseEdge {
  readonly source: string;
  readonly target: string;
  readonly weight: number;
  readonly confirmations: number;
  readonly rejections: number;
  readonly origin: string;
}

interface SynapseSnapshot {
  readonly total_cycles: number;
  readonly saved_cycles: number;
  readonly token_savings_pct: number;
  readonly edges_count: number;
  readonly edges: ReadonlyArray<SynapseEdge>;
  readonly last_report?: {
    readonly route: string;
    readonly total_inquiries: number;
    readonly resolved_count: number;
    readonly conflict_count: number;
    readonly unknown_count: number;
  } | null;
}

interface SynapsePanelProps {
  readonly t: (key: string, params?: Readonly<Record<string, string | number | boolean>>) => string;
}

export const SynapsePanel: React.FC<SynapsePanelProps> = ({ t }) => {
  const [snap, setSnap] = useState<SynapseSnapshot | null>(null);
  const [source, setSource] = useState('');
  const [target, setTarget] = useState('');
  const [busy, setBusy] = useState(false);

  const load = useCallback(async () => {
    const res = await fetch('/api/ear/synapse', { credentials: 'same-origin' });
    if (res.ok) {
      setSnap((await res.json()) as SynapseSnapshot);
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const reinforce = async (src: string, dst: string, positive: boolean) => {
    setBusy(true);
    await fetch('/api/ear/synapse/reinforce', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source: src, target: dst, positive }),
    });
    await load();
    setBusy(false);
  };

  const addEdge = async (ev: React.FormEvent) => {
    ev.preventDefault();
    if (!source.trim() || !target.trim()) {
      return;
    }
    setBusy(true);
    await fetch('/api/ear/synapse/reinforce', {
      method: 'POST',
      credentials: 'same-origin',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ source: source.trim(), target: target.trim(), weight: 0.7 }),
    });
    setSource('');
    setTarget('');
    await load();
    setBusy(false);
  };

  const removeEdge = async (src: string, dst: string) => {
    setBusy(true);
    await fetch(
      `/api/ear/synapse/edge?source=${encodeURIComponent(src)}&target=${encodeURIComponent(dst)}`,
      { method: 'DELETE', credentials: 'same-origin' },
    );
    await load();
    setBusy(false);
  };

  return (
    <section className="rounded-2xl border border-slate-200/70 bg-white/80 p-4 shadow-sm dark:border-slate-700/70 dark:bg-slate-900/70">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2">
          <BrainCircuit className="h-5 w-5 text-indigo-500" aria-hidden="true" />
          <div>
            <h3 className="text-sm font-bold">{t('syn_title')}</h3>
            <p className="text-xs text-slate-500">{t('syn_subtitle')}</p>
          </div>
        </div>
        {snap && (
          <div className="flex flex-wrap gap-2 text-xs font-semibold">
            <span className="rounded-full bg-emerald-500/15 px-2.5 py-1 text-emerald-700 dark:text-emerald-300">
              {t('syn_savings', { pct: snap.token_savings_pct })}
            </span>
            <span className="rounded-full bg-slate-500/10 px-2.5 py-1">
              {t('syn_edges_count', { count: snap.edges_count })}
            </span>
          </div>
        )}
      </div>

      {snap?.last_report && (
        <div className="mt-3 grid grid-cols-2 gap-2 cq-sm:grid-cols-4">
          <div className="rounded-xl bg-slate-100/80 p-2.5 text-xs dark:bg-slate-800/70">
            <span className="block text-slate-500">{t('syn_route')}</span>
            <strong>{snap.last_report.route}</strong>
          </div>
          <div className="rounded-xl bg-slate-100/80 p-2.5 text-xs dark:bg-slate-800/70">
            <span className="block text-slate-500">{t('syn_inquiries')}</span>
            <strong>{snap.last_report.total_inquiries}</strong>
          </div>
          <div className="rounded-xl bg-slate-100/80 p-2.5 text-xs dark:bg-slate-800/70">
            <span className="block text-slate-500">{t('syn_resolved')}</span>
            <strong>{snap.last_report.resolved_count}</strong>
          </div>
          <div className="rounded-xl bg-slate-100/80 p-2.5 text-xs dark:bg-slate-800/70">
            <span className="block text-slate-500">{t('syn_conflicts')}</span>
            <strong>{snap.last_report.conflict_count}</strong>
          </div>
        </div>
      )}

      <form onSubmit={(e) => void addEdge(e)} className="mt-3 grid grid-cols-1 gap-2 cq-sm:grid-cols-3">
        <input
          value={source}
          onChange={(e) => setSource(e.target.value)}
          placeholder={t('syn_source_ph')}
          className="rounded-lg border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
        />
        <input
          value={target}
          onChange={(e) => setTarget(e.target.value)}
          placeholder={t('syn_target_ph')}
          className="rounded-lg border border-slate-300 bg-transparent px-2.5 py-1.5 text-xs dark:border-slate-700"
        />
        <button
          type="submit"
          disabled={busy}
          className="inline-flex items-center justify-center gap-1 rounded-lg bg-indigo-600 px-3 py-1.5 text-xs font-semibold text-white"
        >
          <Plus className="h-3.5 w-3.5" aria-hidden="true" />
          {t('syn_add_edge')}
        </button>
      </form>

      <ul className="mt-3 flex max-h-56 flex-col gap-1.5 overflow-y-auto">
        {(snap?.edges ?? []).slice(0, 12).map((edge) => (
          <li
            key={`${edge.source}->${edge.target}`}
            className="flex items-center justify-between gap-2 rounded-lg bg-slate-100/70 px-2.5 py-1.5 text-xs dark:bg-slate-800/60"
          >
            <span className="truncate">
              <strong>{edge.source}</strong> → <strong>{edge.target}</strong>{' '}
              <span className="text-slate-500">({Math.round(edge.weight * 100)}%)</span>
            </span>
            <div className="flex shrink-0 items-center gap-1">
              <button
                type="button"
                disabled={busy}
                aria-label={t('syn_boost')}
                onClick={() => void reinforce(edge.source, edge.target, true)}
                className="rounded p-1 hover:bg-emerald-500/20"
              >
                <ThumbsUp className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
              <button
                type="button"
                disabled={busy}
                aria-label={t('syn_weaken')}
                onClick={() => void reinforce(edge.source, edge.target, false)}
                className="rounded p-1 hover:bg-amber-500/20"
              >
                <ThumbsDown className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
              <button
                type="button"
                disabled={busy}
                aria-label={t('syn_remove')}
                onClick={() => void removeEdge(edge.source, edge.target)}
                className="rounded p-1 hover:bg-rose-500/20"
              >
                <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
              </button>
            </div>
          </li>
        ))}
      </ul>
    </section>
  );
};
