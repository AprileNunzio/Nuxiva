import React, { useCallback, useEffect, useState } from 'react';
import { Activity, AlertCircle, Loader2, RefreshCw } from 'lucide-react';
import { ControlScope } from '../console/data/nodeConsoleApi';
import { ModuleFrame } from '../shared/components/ModuleFrame';
import { fetchNodeTasks, terminateTask, toggleNodeCapability } from './api';
import { useTaskManagerI18n } from './scope';
import { NodeCapabilities, NodeTasksSummary } from './types';
import { CapabilityPanel } from './components/CapabilityPanel';
import { MetricCards } from './components/MetricCards';
import { ProcessPanel } from './components/ProcessPanel';

interface TaskManagerViewProps {
  readonly nodeId?: string;
  readonly scope?: ControlScope;
  readonly initialPayload?: Record<string, unknown>;
}

export const View: React.FC<TaskManagerViewProps> = ({ nodeId = '', scope = 'mesh', initialPayload }) => {
  const { t } = useTaskManagerI18n();
  const targetId = nodeId || (typeof initialPayload?.nodeId === 'string' ? initialPayload.nodeId : 'virtual_core');
  const safeScope = scope || 'mesh';

  const [summary, setSummary] = useState<NodeTasksSummary | null>(null);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [refreshInterval, setRefreshInterval] = useState<number>(2000);
  const [terminatingPid, setTerminatingPid] = useState<number | null>(null);
  const [togglingCap, setTogglingCap] = useState<string | null>(null);

  const loadData = useCallback(async () => {
    try {
      const data = await fetchNodeTasks(targetId);
      setSummary(data);
      setError(null);
    } catch (err) {
      setError(err instanceof Error ? err.message : t('error_loading_tasks'));
    } finally {
      setLoading(false);
    }
  }, [targetId, t]);

  useEffect(() => {
    void loadData();
    if (refreshInterval <= 0) return;
    const timer = setInterval(() => {
      void loadData();
    }, refreshInterval);
    return () => clearInterval(timer);
  }, [loadData, refreshInterval]);

  const handleTerminate = async (pid: number, name: string) => {
    if (terminatingPid) return;
    try {
      setTerminatingPid(pid);
      await terminateTask(targetId, pid);
      await loadData();
    } catch (err) {
      setError(err instanceof Error ? err.message : `${t('error_terminating_process')} (${name})`);
    } finally {
      setTerminatingPid(null);
    }
  };

  const handleToggleCapability = async (capability: keyof NodeCapabilities) => {
    if (!summary || togglingCap) return;
    const currentVal = Boolean(summary.capabilities?.[capability]);
    try {
      setTogglingCap(capability);
      const res = await toggleNodeCapability(targetId, capability, !currentVal);
      setSummary((prev) => (prev ? { ...prev, capabilities: res.capabilities } : null));
    } catch (err) {
      setError(err instanceof Error ? err.message : t('error_toggling_capability'));
    } finally {
      setTogglingCap(null);
    }
  };

  return (
    <ModuleFrame
      icon={Activity}
      title={t('title')}
      subtitle={t('description')}
      badge={targetId ? `${targetId} (${t(`scope_${safeScope}`)})` : t(`scope_${safeScope}`)}
    >
      <div className="flex flex-col gap-5">
        <div className="flex flex-col sm:flex-row sm:items-center justify-between gap-3">
          <div className="flex items-center gap-2">
            <span className="font-mono text-xs text-slate-400">
              {t('target_node')}: <strong className="text-cyan-300">{targetId}</strong>
            </span>
          </div>

          <div className="flex items-center gap-2 flex-wrap">
            <div className="flex items-center gap-1 rounded-xl border border-slate-800 bg-slate-900/80 px-2 py-1 text-xs">
              <span className="text-[11px] text-slate-400 font-mono">{t('refresh_rate')}:</span>
              {[
                { label: '1s', val: 1000 },
                { label: '2s', val: 2000 },
                { label: '5s', val: 5000 },
                { label: t('rate_pause'), val: 0 },
              ].map((opt) => (
                <button
                  key={opt.val}
                  type="button"
                  onClick={() => setRefreshInterval(opt.val)}
                  className={`rounded-lg px-2 py-0.5 text-[11px] font-semibold transition ${
                    refreshInterval === opt.val
                      ? 'bg-cyan-500/20 text-cyan-300 border border-cyan-400/40'
                      : 'text-slate-400 hover:text-white'
                  }`}
                >
                  {opt.label}
                </button>
              ))}
            </div>

            <button
              type="button"
              onClick={() => void loadData()}
              disabled={loading}
              className="flex items-center gap-1.5 rounded-xl border border-slate-800 bg-slate-900/80 px-3 py-1.5 text-xs font-semibold text-slate-300 hover:border-slate-700 hover:text-white transition disabled:opacity-50"
            >
              <RefreshCw className={`h-3.5 w-3.5 ${loading ? 'animate-spin text-cyan-300' : ''}`} />
              {t('refresh')}
            </button>
          </div>
        </div>

        {error && (
          <div className="flex items-center gap-2 rounded-xl border border-rose-500/40 bg-rose-500/10 p-3 text-xs text-rose-300">
            <AlertCircle className="h-4 w-4 shrink-0 text-rose-400" />
            <span>{error}</span>
          </div>
        )}

        {loading && !summary && (
          <div className="flex flex-col items-center justify-center p-14 text-slate-400 gap-3">
            <Loader2 className="h-8 w-8 animate-spin text-cyan-400" />
            <span className="text-xs">{t('loading_tasks')}...</span>
          </div>
        )}

        {summary && (
          <>
            <MetricCards summary={summary} />

            <CapabilityPanel capabilities={summary.capabilities} togglingCap={togglingCap} onToggle={(cap) => void handleToggleCapability(cap)} />

            <ProcessPanel processes={summary.processes ?? []} terminatingPid={terminatingPid} onTerminate={(pid, name) => void handleTerminate(pid, name)} />
          </>
        )}
      </div>
    </ModuleFrame>
  );
};

export default View;
