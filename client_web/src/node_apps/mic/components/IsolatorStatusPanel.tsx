import React, { useMemo } from 'react';
import { ShieldCheck, Sparkles } from 'lucide-react';
import { detectWebIsolatorCapabilities } from '../data/webIsolator';
import { useMicI18n } from '../scope';

interface Props {
  readonly settings: Readonly<Record<string, string | number | boolean>>;
}

export const IsolatorStatusPanel: React.FC<Props> = ({ settings }) => {
  const { t } = useMicI18n();
  const caps = useMemo(() => detectWebIsolatorCapabilities(), []);
  const engine = String(settings.NUXIVA_EAR_ENHANCE_ENGINE || 'auto');
  const preset = String(settings.NUXIVA_EAR_ISOLATOR_PRESET || 'auto');
  const farField = settings.NUXIVA_EAR_FAR_FIELD_GUARD !== false && String(settings.NUXIVA_EAR_FAR_FIELD_GUARD) !== '0';
  const streaming = settings.NUXIVA_EAR_ISOLATOR_STREAM === true || String(settings.NUXIVA_EAR_ISOLATOR_STREAM) === '1';

  return (
    <section className="rounded-xl border border-white/10 bg-white/[0.03] p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-sm font-semibold text-white">
          <Sparkles className="h-4 w-4 shrink-0 text-emerald-400" />
          <span>{t('isolator_status_title')}</span>
        </div>
        <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-0.5 text-xs font-medium text-emerald-300">
          <ShieldCheck className="h-3.5 w-3.5" />
          {t(`isolator_backend_${caps.backend}`)}
        </span>
      </div>
      <p className="mt-1.5 text-xs leading-relaxed text-white/65">
        {t('isolator_status_desc')}
      </p>
      <div className="mt-3 grid grid-cols-1 gap-2 cq-sm:grid-cols-2">
        <div className="rounded-lg border border-white/10 bg-black/20 px-3 py-2">
          <div className="text-[11px] text-white/50">{t('isolator_stat_engine')}</div>
          <div className="mt-0.5 truncate text-xs font-medium text-white">
            {t(`option_NUXIVA_EAR_ENHANCE_ENGINE_${engine}`)}
          </div>
        </div>
        <div className="rounded-lg border border-white/10 bg-black/20 px-3 py-2">
          <div className="text-[11px] text-white/50">{t('isolator_stat_preset')}</div>
          <div className="mt-0.5 truncate text-xs font-medium text-white">
            {t(`option_NUXIVA_EAR_ISOLATOR_PRESET_${preset}`)}
          </div>
        </div>
        <div className="rounded-lg border border-white/10 bg-black/20 px-3 py-2">
          <div className="text-[11px] text-white/50">{t('isolator_stat_far_field')}</div>
          <div className="mt-0.5 text-xs font-medium text-white">
            {farField ? t('isolator_state_active') : t('isolator_state_off')}
          </div>
        </div>
        <div className="rounded-lg border border-white/10 bg-black/20 px-3 py-2">
          <div className="text-[11px] text-white/50">{t('isolator_stat_stream')}</div>
          <div className="mt-0.5 text-xs font-medium text-white">
            {streaming ? t('isolator_state_active') : t('isolator_state_utterance')}
          </div>
        </div>
      </div>
    </section>
  );
};
