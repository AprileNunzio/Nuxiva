import React, { useCallback, useEffect, useState } from 'react';
import { AudioLines } from 'lucide-react';

interface AmbientStatus {
  readonly available: boolean;
  readonly windows?: number;
  readonly latency_ms?: number;
  readonly events?: number;
  readonly suppressed?: number;
  readonly overruns?: number;
  readonly reference_active?: boolean;
  readonly static_lags?: ReadonlyArray<number>;
  readonly separator_mode?: string;
  readonly backbone_mode?: string;
  readonly stems?: { readonly speech: number; readonly media: number; readonly ambient: number };
  readonly scene?: { readonly label: string; readonly confidence: number };
  readonly direction?: {
    readonly class: string;
    readonly azimuth_deg: number | null;
    readonly zone?: string;
    readonly beamformed?: boolean;
  };
  readonly echo?: { readonly erle_db: number };
  readonly baseline?: {
    readonly bucket: string;
    readonly samples: number;
    readonly ready: boolean;
    readonly zscore: number;
    readonly anomalous: boolean;
  };
  readonly av_fusion?: {
    readonly active: boolean;
    readonly tv_on: boolean;
    readonly lip_sync: string;
    readonly room: string;
  };
  readonly last_event?: { readonly event: string; readonly confidence: number; readonly zone?: string };
}

interface AmbientBusPanelProps {
  readonly t: (key: string, params?: Readonly<Record<string, string | number | boolean>>) => string;
}

const REFRESH_MS = 3000;

const Stat: React.FC<{ readonly label: string; readonly value: string | number }> = ({ label, value }) => (
  <div className="rounded-xl bg-slate-100/80 p-2.5 text-xs dark:bg-slate-800/70">
    <span className="block text-slate-500">{label}</span>
    <strong>{value}</strong>
  </div>
);

export const AmbientBusPanel: React.FC<AmbientBusPanelProps> = ({ t }) => {
  const [status, setStatus] = useState<AmbientStatus | null>(null);

  const load = useCallback(async () => {
    const res = await fetch('/api/ear/synapse/live', { credentials: 'same-origin' });
    if (res.ok) {
      setStatus((await res.json()) as AmbientStatus);
    }
  }, []);

  useEffect(() => {
    void load();
    const timer = window.setInterval(() => void load(), REFRESH_MS);
    return () => window.clearInterval(timer);
  }, [load]);

  const pct = (value: number | undefined) => `${Math.round((value ?? 0) * 100)}%`;

  return (
    <section className="rounded-2xl border border-slate-200/70 bg-white/80 p-4 shadow-sm dark:border-slate-700/70 dark:bg-slate-900/70">
      <div className="flex items-center gap-2">
        <AudioLines className="h-5 w-5 text-sky-500" aria-hidden="true" />
        <div>
          <h3 className="text-sm font-bold">{t('amb_title')}</h3>
          <p className="text-xs text-slate-500">{t('amb_subtitle')}</p>
        </div>
      </div>
      {!status?.available ? (
        <p className="mt-3 text-xs text-slate-500">{t('amb_offline')}</p>
      ) : (
        <div className="mt-3 grid grid-cols-2 gap-2 cq-sm:grid-cols-4">
          <Stat label={t('amb_windows')} value={status.windows ?? 0} />
          <Stat label={t('amb_latency')} value={status.latency_ms ?? 0} />
          <Stat label={t('amb_events')} value={status.events ?? 0} />
          <Stat label={t('amb_suppressed')} value={status.suppressed ?? 0} />
          <Stat label={t('amb_stem_speech')} value={pct(status.stems?.speech)} />
          <Stat label={t('amb_stem_media')} value={pct(status.stems?.media)} />
          <Stat label={t('amb_stem_ambient')} value={pct(status.stems?.ambient)} />
          <Stat label={t('amb_overruns')} value={status.overruns ?? 0} />
          <Stat label={t('amb_scene')} value={status.scene?.label ?? t('amb_none')} />
          <Stat
            label={t('amb_direction')}
            value={`${status.direction?.class ?? t('amb_none')}${
              status.direction?.azimuth_deg == null ? '' : ` ${status.direction.azimuth_deg}°`
            }`}
          />
          <Stat label={t('amb_zone')} value={status.direction?.zone ?? t('amb_none')} />
          <Stat label={t('amb_echo')} value={status.echo?.erle_db ?? 0} />
          <Stat
            label={t('amb_reference')}
            value={status.reference_active ? t('amb_reference_on') : t('amb_reference_off')}
          />
          <Stat label={t('amb_static_sources')} value={(status.static_lags ?? []).length} />
          <Stat
            label={t('amb_baseline')}
            value={
              status.baseline
                ? `${status.baseline.bucket} (z=${status.baseline.zscore})`
                : t('amb_none')
            }
          />
          <Stat
            label={t('amb_av_fusion')}
            value={
              status.av_fusion?.active
                ? `${status.av_fusion.lip_sync}${status.av_fusion.tv_on ? ' · TV' : ''}`
                : t('amb_none')
            }
          />
          <Stat
            label={t('amb_engines')}
            value={`${status.separator_mode ?? 'soft_mask'} / ${status.backbone_mode ?? 'dsp_shared'}`}
          />
          <Stat
            label={t('amb_last_event')}
            value={
              status.last_event
                ? `${status.last_event.event} (${pct(status.last_event.confidence)})`
                : t('amb_none')
            }
          />
        </div>
      )}
    </section>
  );
};
