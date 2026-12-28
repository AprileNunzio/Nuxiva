import React from 'react';
import { Cpu, HardDrive, Thermometer, Zap } from 'lucide-react';
import { useTaskManagerI18n } from '../scope';
import { NodeTasksSummary } from '../types';

const getMetricColor = (pct: number) => {
  if (pct >= 85) return 'from-rose-500 to-amber-500 text-rose-300';
  if (pct >= 65) return 'from-amber-500 to-yellow-500 text-amber-300';
  return 'from-emerald-400 to-cyan-400 text-emerald-300';
};

export const MetricCards: React.FC<{ readonly summary: NodeTasksSummary }> = ({ summary }) => {
  const { t } = useTaskManagerI18n();
  return (
    <div className="grid gap-4 cq-sm:grid-cols-2 cq-lg:grid-cols-3">
      <div className="rounded-2xl border border-slate-800 bg-slate-900/70 backdrop-blur-md p-4 sm:p-5 flex flex-col justify-between gap-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <span className="flex h-9 w-9 items-center justify-center rounded-xl border border-cyan-400/30 bg-cyan-400/10 text-cyan-300">
              <Cpu className="h-5 w-5" />
            </span>
            <div>
              <strong className="text-xs font-bold uppercase tracking-wider text-slate-300">CPU</strong>
              <span className="block text-[11px] font-mono text-slate-400">
                {summary.cpu?.cores ?? 1} {t('cores_logical')} • {summary.cpu?.freq_mhz ?? 0} MHz
              </span>
            </div>
          </div>
          <strong className={`font-mono text-2xl font-black ${getMetricColor(summary.cpu?.percent ?? 0)}`}>
            {summary.cpu?.percent ?? 0}%
          </strong>
        </div>

        <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
          <div
            style={{ width: `${Math.min(100, summary.cpu?.percent ?? 0)}%` }}
            className={`h-full rounded-full bg-gradient-to-r transition-all duration-300 ${getMetricColor(
              summary.cpu?.percent ?? 0,
            )}`}
          />
        </div>
      </div>

      <div className="rounded-2xl border border-slate-800 bg-slate-900/70 backdrop-blur-md p-4 sm:p-5 flex flex-col justify-between gap-3">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5">
            <span className="flex h-9 w-9 items-center justify-center rounded-xl border border-purple-400/30 bg-purple-400/10 text-purple-300">
              <HardDrive className="h-5 w-5" />
            </span>
            <div>
              <strong className="text-xs font-bold uppercase tracking-wider text-slate-300">RAM</strong>
              <span className="block text-[11px] font-mono text-slate-400">
                {summary.ram?.used_gb ?? 0} GB / {summary.ram?.total_gb ?? 0} GB
              </span>
            </div>
          </div>
          <strong className={`font-mono text-2xl font-black ${getMetricColor(summary.ram?.percent ?? 0)}`}>
            {summary.ram?.percent ?? 0}%
          </strong>
        </div>

        <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
          <div
            style={{ width: `${Math.min(100, summary.ram?.percent ?? 0)}%` }}
            className={`h-full rounded-full bg-gradient-to-r transition-all duration-300 ${getMetricColor(
              summary.ram?.percent ?? 0,
            )}`}
          />
        </div>
      </div>

      <div className="rounded-2xl border border-slate-800 bg-slate-900/70 backdrop-blur-md p-4 sm:p-5 flex flex-col justify-between gap-3 cq-sm:col-span-2 cq-lg:col-span-1">
        <div className="flex items-center justify-between">
          <div className="flex items-center gap-2.5 min-w-0">
            <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl border border-emerald-400/30 bg-emerald-400/10 text-emerald-300">
              <Zap className="h-5 w-5" />
            </span>
            <div className="min-w-0">
              <strong className="text-xs font-bold uppercase tracking-wider text-slate-300 truncate block">
                {summary.gpu ? summary.gpu.name : summary.gpu_hint ? summary.gpu_hint.name : t('gpu_not_detected')}
              </strong>
              <span className="block text-[11px] font-mono text-slate-400">
                {summary.gpu
                  ? `${Math.round(summary.gpu.memory_used_mb)} MB / ${Math.round(summary.gpu.memory_total_mb)} MB`
                  : summary.gpu_hint
                    ? t('gpu_driver_missing')
                    : t('gpu_integrated_cpu')}
              </span>
            </div>
          </div>
          {summary.gpu ? (
            <div className="text-right">
              <strong className={`font-mono text-2xl font-black ${getMetricColor(summary.gpu.utilization_percent)}`}>
                {summary.gpu.utilization_percent}%
              </strong>
              <span className="flex items-center justify-end gap-1 text-[10px] font-mono text-amber-300">
                <Thermometer className="h-3 w-3" />
                {summary.gpu.temperature_c}°C
              </span>
            </div>
          ) : (
            <span className="rounded-full border border-slate-700 bg-slate-800 px-2 py-0.5 text-[10px] font-mono text-slate-400">
              {t('gpu_software_render')}
            </span>
          )}
        </div>

        <div className="h-2 w-full overflow-hidden rounded-full bg-slate-800">
          <div
            style={{
              width: `${
                summary.gpu && summary.gpu.memory_total_mb > 0
                  ? Math.min(100, Math.round((summary.gpu.memory_used_mb / summary.gpu.memory_total_mb) * 100))
                  : 0
              }%`,
            }}
            className="h-full rounded-full bg-gradient-to-r from-emerald-400 to-teal-400 transition-all duration-300"
          />
        </div>
      </div>
    </div>
  );
};
