import { AlertTriangle, Lightbulb, Mic } from 'lucide-react';
import type { WizardApi } from './useWizard';
import { warningKey } from './errors';
import { PRIMARY, SECONDARY } from './fieldClass';

interface Props {
  readonly w: WizardApi;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export function StepStreams({ w, t }: Props) {
  const result = w.status?.result;
  if (!result) {
    return null;
  }
  const { selection, setSelection } = w;
  const advice = result.advice ?? [];
  const nameOf = (token: string) => result.streams.find((s) => s.token === token)?.name || token;
  return (
    <div className="flex flex-col gap-4">
      <div className="rounded-xl border border-outline-variant/60 bg-surface-container-high p-3">
        <div className="text-sm font-bold text-on-surface">{[result.device.vendor, result.device.model].filter(Boolean).join(' ') || result.host}</div>
        <div className="text-[11px] text-on-surface-variant">
          {result.host} · {t(`method_${result.method}`)}
          {result.device.firmware ? ` · ${result.device.firmware}` : ''}
        </div>
      </div>
      {result.warnings.length > 0 && (
        <ul className="flex flex-col gap-1">
          {result.warnings.map((warn) => (
            <li key={warn.code} className="flex items-start gap-2 text-xs text-on-surface-variant">
              <AlertTriangle className="mt-0.5 h-3.5 w-3.5 shrink-0 text-amber-500" />
              <span>{t(warningKey(warn.code))}</span>
            </li>
          ))}
        </ul>
      )}
      {advice.length > 0 && (
        <div className="rounded-xl border border-primary/30 bg-primary/5 p-3">
          <div className="mb-1 flex items-center gap-2 text-xs font-bold text-on-surface">
            <Lightbulb className="h-3.5 w-3.5 text-primary" />
            <span>{t('advice_title')}</span>
          </div>
          <ul className="flex flex-col gap-1">
            {advice.map((a) => (
              <li key={`${a.stream}-${a.topic}`} className="text-xs text-on-surface-variant">
                {t(`advice_${a.topic}`, { name: nameOf(a.stream), current: a.current, wanted: a.wanted })}
              </li>
            ))}
          </ul>
        </div>
      )}
      <fieldset className="flex flex-col gap-2">
        <legend className="mb-1 text-xs font-bold text-on-surface">{t('streams_pick')}</legend>
        <div className="os-tiles [--tile-min:16rem]">
          {result.streams.map((s) => {
            const isMain = selection.main === s.token;
            const isSub = selection.sub === s.token;
            return (
              <div
                key={s.token}
                className={`flex flex-col gap-2 rounded-xl border p-3 ${isMain || isSub ? 'border-primary bg-primary/5' : 'border-outline-variant bg-surface-container-high'}`}
              >
                <div className="flex items-center justify-between gap-2">
                  <span className="truncate text-sm font-bold text-on-surface">{s.name || s.token}</span>
                  {s.audio && <Mic className="h-3.5 w-3.5 text-on-surface-variant" aria-label={t('streams_audio')} />}
                </div>
                <div className="text-[11px] text-on-surface-variant">
                  {s.width}×{s.height} · {s.codec.toUpperCase()} · {s.fps} fps
                  {s.bitrate_kbps > 0 ? ` · ${s.bitrate_kbps} kbps` : ''}
                </div>
                <div className="text-[11px] font-semibold text-on-surface-variant">
                  {s.verified ? t('streams_verified') : t('streams_unverified')}
                </div>
                <div className="flex flex-wrap gap-3 pt-1">
                  <label className="flex items-center gap-1.5 text-xs text-on-surface">
                    <input type="radio" name="cam-wiz-main" checked={isMain} onChange={() => setSelection({ ...selection, main: s.token })} />
                    <span>{t('streams_main')}</span>
                  </label>
                  <label className="flex items-center gap-1.5 text-xs text-on-surface">
                    <input
                      type="checkbox"
                      checked={isSub}
                      onChange={() => setSelection({ ...selection, sub: isSub ? '' : s.token })}
                    />
                    <span>{t('streams_sub')}</span>
                  </label>
                </div>
              </div>
            );
          })}
        </div>
      </fieldset>
      <div className="flex flex-wrap justify-end gap-2">
        <button type="button" onClick={w.back} className={SECONDARY}>
          {t('back')}
        </button>
        <button type="button" onClick={() => w.setStep('finish')} disabled={selection.main === ''} className={PRIMARY}>
          {t('next')}
        </button>
      </div>
    </div>
  );
}
