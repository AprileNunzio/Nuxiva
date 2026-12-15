import React, { useEffect, useMemo, useState } from 'react';
import { Activity, AudioLines, Cpu, Languages, Mic, SlidersHorizontal, Trash2 } from 'lucide-react';
import { useScopedI18n } from '../../shared/i18n/useScopedI18n';
import { AppFrame, Btn, Empty, List, Loading, Panel, Stat, StatRow, Unreachable } from '../shared/kit';
import { FeatureRow } from '../shared/featureTypes';
import { SettingsEditor } from '../shared/SettingsEditor';
import { useAction, useResource } from '../shared/useResource';
import { useFeature } from '../shared/useFeature';
import {
  enrollmentScriptUrl,
  idiolectUrl,
  journalUrl,
  parseEnrollmentScript,
  parseIdiolect,
  parseJournal,
  parseReviews,
  parseTelemetry,
  purgeJournal,
  reviewsUrl,
  telemetryUrl,
} from './api';
import { DeepReviewPanel } from './components/DeepReviewPanel';
import { EnterpriseTelemetryPanel } from './components/EnterpriseTelemetryPanel';
import { SynapsePanel } from './components/SynapsePanel';
import { AmbientBusPanel } from './components/AmbientBusPanel';
import { EntryCard } from './components/EntryCard';
import { Filters } from './components/Filters';
import { GuidedEnrollmentPanel } from './components/GuidedEnrollmentPanel';
import { IdiolectPanel } from './components/IdiolectPanel';
import { LivePanel } from './components/LivePanel';
import { EarFilters } from './types';

const PAGE = 40;
const REFRESH_MS = 6000;
const SETTING_KEYS = [
  'NUXIVA_EAR_CONTINUOUS_STREAM', 'NUXIVA_EAR_ADDRESSEE_FILTER',
  'NUXIVA_EAR_LIVE', 'NUXIVA_EAR_LIVE_SPEAKER', 'NUXIVA_CAPTIONS', 'NUXIVA_CAPTIONS_SCOPE', 'NUXIVA_CAPTIONS_SPEAKER',
  'NUXIVA_CAPTIONS_SIZE', 'NUXIVA_CAPTIONS_POSITION', 'NUXIVA_CAPTIONS_HOLD', 'NUXIVA_EAR_JOURNAL', 'NUXIVA_EAR_JOURNAL_AUDIO',
  'NUXIVA_EAR_JOURNAL_FULL', 'NUXIVA_EAR_JOURNAL_DAYS', 'NUXIVA_EAR_JOURNAL_AUDIO_DAYS', 'NUXIVA_EAR_JOURNAL_MAX_MB',
];

const narrow = (feature: FeatureRow): FeatureRow => ({ ...feature, settings: feature.settings.filter((setting) => SETTING_KEYS.includes(setting.key)) });

export const View: React.FC = () => {
  const { t, lang } = useScopedI18n('core_apps/ear_log');
  const [filters, setFilters] = useState<EarFilters>({ kind: '', verdict: '', speaker: '', query: '', limit: PAGE });
  const [typed, setTyped] = useState('');
  const [showSettings, setShowSettings] = useState(false);
  const [confirmPurge, setConfirmPurge] = useState(false);
  const { data, error, loading, reload } = useResource<unknown>(journalUrl(filters), REFRESH_MS);
  const { data: reviewData, reload: reloadReviews } = useResource<unknown>(reviewsUrl(8), REFRESH_MS * 2);
  const { data: idiolectData, reload: reloadIdiolect } = useResource<unknown>(idiolectUrl(), REFRESH_MS * 3);
  const { data: scriptData } = useResource<unknown>(enrollmentScriptUrl(lang), 0);
  const { data: telemetryData, reload: reloadTelemetry } = useResource<unknown>(telemetryUrl(), REFRESH_MS * 3);
  const { feature, reload: reloadFeature } = useFeature('ear', 0);
  const { busy, run } = useAction(reload);
  const journal = useMemo(() => (data === null ? null : parseJournal(data)), [data]);
  const reviews = useMemo(() => (reviewData === null ? null : parseReviews(reviewData)), [reviewData]);
  const idiolect = useMemo(() => (idiolectData === null ? null : parseIdiolect(idiolectData)), [idiolectData]);
  const script = useMemo(() => (scriptData === null ? null : parseEnrollmentScript(scriptData)), [scriptData]);
  const telemetry = useMemo(() => (telemetryData === null ? null : parseTelemetry(telemetryData)), [telemetryData]);

  useEffect(() => {
    const timer = window.setTimeout(() => setFilters((state) => (state.query === typed ? state : { ...state, query: typed, limit: PAGE })), 350);
    return () => window.clearTimeout(timer);
  }, [typed]);

  const change = (next: Partial<EarFilters>) => {
    if (next.query !== undefined) {
      setTyped(next.query);
      return;
    }
    setFilters((state) => ({ ...state, ...next, limit: PAGE }));
  };

  const purge = async () => {
    if (!confirmPurge) {
      setConfirmPurge(true);
      return;
    }
    setConfirmPurge(false);
    await run(purgeJournal, 'ear_log_failed');
  };

  if (loading && !journal) {
    return <Loading label={t('loading')} />;
  }
  if (!journal) {
    return <Unreachable label={t(error ? 'unreachable' : 'loading')} />;
  }

  return (
    <AppFrame
      title={t('title')}
      description={t('description')}
      onReload={() => {
        reload();
        reloadReviews();
        reloadIdiolect();
        reloadTelemetry();
      }}
      actions={
        <Btn tone="slate" onClick={() => setShowSettings((value) => !value)}>
          <SlidersHorizontal className="h-3.5 w-3.5" aria-hidden="true" />
          {t(showSettings ? 'settings_close' : 'settings_open')}
        </Btn>
      }
    >
      <StatRow>
        <Stat label={t('stat_total')} value={journal.stats.total} tone="cyan" />
        <Stat label={t('stat_pending')} value={journal.stats.pending} tone="amber" />
        <Stat label={t('stat_wrong')} value={journal.stats.wrong} tone="rose" />
        <Stat label={t('stat_audio')} value={journal.stats.audioMb} tone="purple" />
      </StatRow>
      <div className="mt-4 grid gap-4">
        <Panel title={t('live_title')} icon={<Mic className="h-4 w-4 text-emerald-700" aria-hidden="true" />}>
          <LivePanel live={journal.live} t={t} />
          <p className="mt-2 text-xs text-slate-500">{t('privacy_note')}</p>
        </Panel>
        <Panel title={t('enroll_title')} icon={<AudioLines className="h-4 w-4 text-indigo-700" aria-hidden="true" />}>
          <GuidedEnrollmentPanel script={script} people={journal.people} busy={busy} lang={lang} t={t} run={run} onCertified={reloadIdiolect} />
        </Panel>
        <Panel title={t('deep_review_title')} icon={<Cpu className="h-4 w-4 text-cyan-700" aria-hidden="true" />}>
          <DeepReviewPanel feed={reviews} t={t} />
        </Panel>
        <Panel title={t('idiolect_title')} icon={<Languages className="h-4 w-4 text-indigo-700" aria-hidden="true" />}>
          <IdiolectPanel feed={idiolect} people={journal.people} busy={busy} t={t} run={run} onChanged={reloadIdiolect} />
        </Panel>
        <Panel title={t('ent_title')} icon={<Activity className="h-4 w-4 text-emerald-700" aria-hidden="true" />}>
          <EnterpriseTelemetryPanel telemetry={telemetry} people={journal.people} busy={busy} t={t} run={run} onErased={() => {
            reload();
            reloadIdiolect();
            reloadTelemetry();
          }} />
        </Panel>
        {showSettings && feature ? (
          <Panel title={t('settings_title')}>
            <SettingsEditor key={feature.id} feature={narrow(feature)} busy={busy} t={t} run={async (task, code) => {
              const result = await run(task, code);
              reloadFeature();
              return result;
            }} />
          </Panel>
        ) : null}
        <Panel
          title={t('journal_title')}
          actions={
            <Btn tone="rose" busy={busy} disabled={journal.stats.total === 0} onClick={() => void purge()}>
              <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
              {t(confirmPurge ? 'purge_confirm' : 'purge')}
            </Btn>
          }
        >
          <Filters filters={{ ...filters, query: typed }} people={journal.people} t={t} onChange={change} />
          {journal.items.length === 0 ? (
            <Empty>{t('empty')}</Empty>
          ) : (
            <List>
              {journal.items.map((entry) => (
                <EntryCard key={entry.id} entry={entry} people={journal.people} busy={busy} lang={lang} t={t} run={run} />
              ))}
            </List>
          )}
          {journal.items.length >= filters.limit && filters.limit < 200 ? (
            <div className="mt-3 flex justify-center">
              <Btn tone="slate" onClick={() => setFilters((state) => ({ ...state, limit: Math.min(200, state.limit + PAGE) }))}>
                {t('more')}
              </Btn>
            </div>
          ) : null}
        </Panel>
        <SynapsePanel t={t} />
        <AmbientBusPanel t={t} />
      </div>
    </AppFrame>
  );
};

export default View;
