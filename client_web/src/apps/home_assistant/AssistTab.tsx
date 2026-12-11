import React from 'react';
import { Panel, Btn, inputClass } from '../shared/kit';
import { MessageSquare, CheckCircle2, AlertTriangle } from 'lucide-react';
import { HomeAssistantState } from './useHomeAssistantView';

export const AssistTab: React.FC<{ readonly s: HomeAssistantState }> = ({ s }) => {
  const { t, assistQuery, setAssistQuery, assistResult, assistBusy, handleAskAssist } = s;
  return (
    <div className="space-y-4">
      <Panel
        title={t('assist_title')}
        icon={<MessageSquare className="h-4 w-4 text-cyan-600" aria-hidden="true" />}
      >
        <p className="mb-3 text-xs text-slate-500">{t('assist_subtitle')}</p>

        <div className="mb-3 flex flex-wrap gap-2">
          {[
            'quanto sta assorbendo tutta la casa?',
            'quanta potenza sta consumando la casa?',
            'quanti gradi ci sono in casa?',
            'spegni tutte le luci',
            'com’è la situazione a casa?',
          ].map((chip) => (
            <button
              key={chip}
              type="button"
              onClick={() => {
                setAssistQuery(chip);
                void handleAskAssist(chip);
              }}
              className="rounded-lg border border-slate-300 bg-white/80 px-2.5 py-1 text-xs text-slate-600 hover:border-cyan-500 hover:text-cyan-800"
            >
              {chip}
            </button>
          ))}
        </div>

        <div className="flex gap-2">
          <input
            type="text"
            value={assistQuery}
            onChange={(e) => setAssistQuery(e.target.value)}
            onKeyDown={(e) => e.key === 'Enter' && void handleAskAssist()}
            placeholder={t('assist_prompt_placeholder')}
            className={`${inputClass} flex-1`}
          />
          <Btn tone="cyan" busy={assistBusy} onClick={() => void handleAskAssist()}>
            {t('assist_send')}
          </Btn>
        </div>

        {assistResult ? (
          <div
            className={`mt-4 rounded-2xl border p-4 ${
              assistResult.ok
                ? 'border-emerald-500/40 bg-emerald-950/30'
                : 'border-rose-500/40 bg-rose-950/30'
            }`}
          >
            <div className="flex items-center gap-2 text-xs font-bold uppercase tracking-wider text-slate-600">
              {assistResult.ok ? (
                <CheckCircle2 className="h-4 w-4 text-emerald-600" aria-hidden="true" />
              ) : (
                <AlertTriangle className="h-4 w-4 text-rose-600" aria-hidden="true" />
              )}
              {t('assist_response')}
            </div>
            <div className="mt-2 text-base font-medium text-slate-900">{assistResult.speech}</div>
            {assistResult.source ? (
              <div className="mt-2 font-mono text-[11px] text-slate-500">
                {t('assist_source')} <span className="text-cyan-700">{assistResult.source}</span>
              </div>
            ) : null}
          </div>
        ) : null}
      </Panel>
    </div>
  );
};
