import { X } from 'lucide-react';
import { useScopedI18n } from '../../../../shared/i18n/useScopedI18n';
import { StepIndicator } from './StepIndicator';
import { StepFind } from './StepFind';
import { StepAccess } from './StepAccess';
import { StepAnalyze } from './StepAnalyze';
import { StepStreams } from './StepStreams';
import { StepFinish } from './StepFinish';
import { errorKey } from './errors';
import { useWizard } from './useWizard';
import type { StepId } from './types';

interface Props {
  readonly onClose: () => void;
  readonly onDone: () => void;
}

export function AddCameraWizard({ onClose, onDone }: Props) {
  const { t } = useScopedI18n('subapps/videosorveglianza/telecamere/wizard');
  const w = useWizard(onDone);
  const close = () => {
    w.release();
    onClose();
  };
  return (
    <section className="mb-6 flex flex-col gap-5 rounded-2xl border border-primary/30 bg-surface-container p-4 shadow-md sm:p-6" aria-labelledby="cam-wiz-title">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h2 id="cam-wiz-title" className="text-base font-bold text-on-surface">
            {t('title')}
          </h2>
          <p className="text-xs text-on-surface-variant">{t('subtitle')}</p>
        </div>
        <button type="button" onClick={close} aria-label={t('cancel')} className="rounded-lg p-1.5 text-on-surface-variant hover:bg-surface-container-high">
          <X className="h-4 w-4" />
        </button>
      </div>
      <StepIndicator current={w.step} label={(id: StepId) => t(`step_${id}`)} />
      {w.error !== '' && (
        <div role="alert" className="rounded-xl border border-error/40 bg-error/10 px-3 py-2 text-xs text-error">
          {t(errorKey(w.error))}
        </div>
      )}
      {w.step === 'find' && <StepFind w={w} t={t} />}
      {w.step === 'access' && <StepAccess w={w} t={t} />}
      {w.step === 'analyze' && <StepAnalyze w={w} t={t} />}
      {w.step === 'streams' && <StepStreams w={w} t={t} />}
      {w.step === 'finish' && <StepFinish w={w} t={t} />}
    </section>
  );
}
