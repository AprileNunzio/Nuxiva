import React, { useMemo, useState } from 'react';
import { Layers, Search, Sparkles } from 'lucide-react';
import { useTaskManagerI18n } from '../scope';
import { ProcessCategory, SystemProcess } from '../types';

interface ProcessPanelProps {
  readonly processes: readonly SystemProcess[];
  readonly terminatingPid: number | null;
  readonly onTerminate: (pid: number, name: string) => void;
}

export const ProcessPanel: React.FC<ProcessPanelProps> = ({ processes, terminatingPid, onTerminate }) => {
  const { t } = useTaskManagerI18n();
  const [search, setSearch] = useState('');
  const [categoryFilter, setCategoryFilter] = useState<'all' | ProcessCategory>('all');

  const filteredProcesses = useMemo(() => {
    const needle = search.toLowerCase();
    return processes.filter((p) => {
      const matchesCategory = categoryFilter === 'all' || p.category === categoryFilter;
      const matchesSearch =
        search.trim() === '' ||
        (p.name || '').toLowerCase().includes(needle) ||
        String(p.pid).includes(search) ||
        (p.user || '').toLowerCase().includes(needle);
      return matchesCategory && matchesSearch;
    });
  }, [processes, categoryFilter, search]);

  const formatCategory = (cat: string) => {
    const key = `cat_${cat}`;
    const localized = t(key);
    return localized === key ? cat : localized;
  };

  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
        <div className="flex items-center gap-2">
          <h3 className="text-xs font-bold uppercase tracking-wider text-slate-300">
            {t('live_processes_title')} ({filteredProcesses.length})
          </h3>
        </div>

        <div className="flex items-center gap-2 flex-wrap">
          <div className="relative">
            <Search className="absolute left-2.5 top-2.5 h-3.5 w-3.5 text-on-surface-variant" />
            <input
              type="text"
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder={t('search_process_placeholder')}
              className="rounded-xl border border-slate-700 bg-slate-900 px-3 py-1.5 pl-8 text-xs text-white placeholder-slate-500 focus:border-cyan-400 focus:outline-hidden"
            />
          </div>

          <div className="flex items-center gap-1 rounded-xl border border-slate-800 bg-slate-900/80 p-0.5 text-xs">
            {[
              { id: 'all' as const, labelKey: 'cat_all' },
              { id: 'ai_engine' as const, labelKey: 'cat_ai_engine' },
              { id: 'nuxiva' as const, labelKey: 'cat_nuxiva' },
              { id: 'system' as const, labelKey: 'cat_system' },
            ].map((cat) => (
              <button
                key={cat.id}
                type="button"
                onClick={() => setCategoryFilter(cat.id)}
                className={`rounded-lg px-2.5 py-1 text-xs font-semibold transition ${
                  categoryFilter === cat.id
                    ? 'bg-cyan-500/20 text-cyan-200 border border-cyan-400/40'
                    : 'text-slate-400 hover:text-white'
                }`}
              >
                {t(cat.labelKey)}
              </button>
            ))}
          </div>
        </div>
      </div>

      <div className="overflow-x-auto rounded-2xl border border-slate-800 bg-slate-900/50">
        <table className="w-full text-left border-collapse text-xs">
          <thead>
            <tr className="border-b border-slate-800 bg-slate-900/90 font-mono text-[11px] uppercase tracking-wider text-slate-400">
              <th className="py-2.5 px-4 font-semibold">{t('col_process')}</th>
              <th className="py-2.5 px-3 font-semibold">{t('col_pid')}</th>
              <th className="py-2.5 px-3 font-semibold">{t('col_category')}</th>
              <th className="py-2.5 px-3 font-semibold text-right">{t('col_cpu')}</th>
              <th className="py-2.5 px-3 font-semibold text-right">{t('col_ram')}</th>
              <th className="py-2.5 px-3 font-semibold text-right">{t('col_gpu')}</th>
              <th className="py-2.5 px-3 font-semibold">{t('col_user')}</th>
              <th className="py-2.5 px-4 font-semibold text-right">{t('col_actions')}</th>
            </tr>
          </thead>
          <tbody className="divide-y divide-slate-800/60 font-mono">
            {filteredProcesses.map((proc: SystemProcess) => {
              const isTerminating = terminatingPid === proc.pid;
              return (
                <tr key={proc.pid} className="hover:bg-slate-800/40 transition">
                  <td className="py-2 px-4 font-sans font-semibold text-white">
                    <div className="flex items-center gap-2">
                      {proc.category === 'ai_engine' && (
                        <Sparkles className="h-3.5 w-3.5 text-cyan-400 shrink-0" />
                      )}
                      {proc.category === 'nuxiva' && <Layers className="h-3.5 w-3.5 text-purple-400 shrink-0" />}
                      <span className="truncate max-w-[14rem]">{proc.name}</span>
                    </div>
                  </td>
                  <td className="py-2 px-3 text-slate-400">{proc.pid}</td>
                  <td className="py-2 px-3">
                    <span
                      className={`rounded-md px-2 py-0.5 text-[10px] font-bold uppercase ${
                        proc.category === 'ai_engine'
                          ? 'border border-cyan-400/40 bg-cyan-400/10 text-cyan-300'
                          : proc.category === 'nuxiva'
                          ? 'border border-purple-400/40 bg-purple-400/10 text-purple-300'
                          : 'border border-slate-700 bg-slate-800 text-slate-400'
                      }`}
                    >
                      {formatCategory(proc.category)}
                    </span>
                  </td>
                  <td className="py-2 px-3 text-right">
                    <span
                      className={`font-bold ${
                        proc.cpu_percent >= 50
                          ? 'text-rose-400'
                          : proc.cpu_percent >= 10
                          ? 'text-amber-300'
                          : 'text-slate-300'
                      }`}
                    >
                      {proc.cpu_percent}%
                    </span>
                  </td>
                  <td className="py-2 px-3 text-right text-slate-300">{proc.ram_mb.toLocaleString()} MB</td>
                  <td className="py-2 px-3 text-right text-slate-400">
                    {proc.gpu_memory_mb > 0 ? (
                      <span className="text-emerald-300 font-bold">{proc.gpu_memory_mb} MB</span>
                    ) : (
                      '—'
                    )}
                  </td>
                  <td className="py-2 px-3 text-slate-400 truncate max-w-[8rem]">{proc.user || '—'}</td>
                  <td className="py-2 px-4 text-right">
                    <button
                      type="button"
                      onClick={() => onTerminate(proc.pid, proc.name)}
                      disabled={isTerminating}
                      title={t('terminate_title')}
                      className="rounded-lg border border-rose-500/30 bg-rose-500/10 px-2.5 py-1 text-[11px] font-sans font-semibold text-rose-300 hover:bg-rose-500/20 transition disabled:opacity-40"
                    >
                      {isTerminating ? '...' : t('terminate_action')}
                    </button>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
};
