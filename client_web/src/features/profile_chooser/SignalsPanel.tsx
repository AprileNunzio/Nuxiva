import React from 'react';
import { Cpu, MemoryStick, MonitorCog, Cloud, Boxes } from 'lucide-react';
import { MachineSignals, Recommendation } from './types';

interface SignalsPanelProps {
  readonly signals: MachineSignals;
  readonly recommendation: Recommendation;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export const SignalsPanel: React.FC<SignalsPanelProps> = ({ signals, recommendation, t }) => {
  const percent = Math.round(recommendation.capacity * 100);
  const chips = [
    { icon: MemoryStick, label: t('signal_ram', { value: signals.ram_gb }) },
    { icon: Cpu, label: t('signal_cores', { value: signals.cores }) },
    { icon: MonitorCog, label: signals.vram_gb > 0 ? t('signal_gpu', { value: signals.vram_gb }) : t('signal_no_gpu') },
    { icon: Boxes, label: t('signal_local_models', { value: signals.local_models }) },
    { icon: Cloud, label: t('signal_cloud', { value: signals.cloud_ready }) },
  ];
  return (
    <section aria-label={t('machine_title')} className="rounded-2xl border border-white/10 bg-white/5 p-4">
      <div className="flex items-center justify-between text-xs font-medium uppercase tracking-wider text-slate-400">
        <span>{t('machine_title')}</span>
        <span className="tabular-nums text-slate-200">{t('capacity_percent', { value: percent })}</span>
      </div>
      <div
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
        aria-label={t('capacity_label')}
        className="mt-2 h-2 overflow-hidden rounded-full bg-white/10"
      >
        <div
          className="h-full rounded-full bg-gradient-to-r from-cyan-400 via-sky-400 to-violet-500 transition-[width] duration-700"
          style={{ width: `${percent}%` }}
        />
      </div>
      <ul className="mt-3 flex flex-wrap gap-2">
        {chips.map(({ icon: Icon, label }) => (
          <li key={label} className="flex items-center gap-1.5 rounded-full border border-white/10 bg-white/5 px-2.5 py-1 text-xs text-slate-200">
            <Icon className="h-3.5 w-3.5 text-sky-300" aria-hidden="true" />
            {label}
          </li>
        ))}
      </ul>
      <ul className="mt-3 space-y-1 text-sm text-slate-300">
        {recommendation.reasons.map((reason) => (
          <li key={reason} className="flex gap-2">
            <span className="mt-2 h-1 w-1 shrink-0 rounded-full bg-sky-300" aria-hidden="true" />
            {t(`reason_${reason}`)}
          </li>
        ))}
      </ul>
    </section>
  );
};
