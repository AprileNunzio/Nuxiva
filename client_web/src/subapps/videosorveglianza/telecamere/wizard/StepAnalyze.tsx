import { Loader2 } from 'lucide-react';
import type { WizardApi } from './useWizard';
import { stageKey } from './errors';
import { SECONDARY } from './fieldClass';

interface Props {
  readonly w: WizardApi;
  readonly t: (key: string, params?: Record<string, string | number>) => string;
}

export function StepAnalyze({ w, t }: Props) {
  const percent = Math.max(0, Math.min(100, w.status?.percent ?? 0));
  const stage = w.status?.stage ?? 'guard';
  return (
    <div className="flex flex-col gap-5 py-4">
      <div className="flex items-center gap-3" role="status" aria-live="polite">
        <Loader2 className="h-5 w-5 animate-spin text-primary" />
        <span className="text-sm font-semibold text-on-surface">{t(stageKey(stage))}</span>
      </div>
      <div
        className="h-2 w-full overflow-hidden rounded-full bg-surface-container-highest"
        role="progressbar"
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={percent}
      >
        <div className="h-full rounded-full bg-primary transition-all" style={{ width: `${percent}%` }} />
      </div>
      <p className="text-xs text-on-surface-variant">{t('analyze_hint')}</p>
      <div className="flex justify-end">
        <button type="button" onClick={w.back} className={SECONDARY}>
          {t('cancel')}
        </button>
      </div>
    </div>
  );
}
