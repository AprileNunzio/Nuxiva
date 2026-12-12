import { useEffect, useState } from 'react';
import { RotateCcw, Save, X } from 'lucide-react';
import { useScopedI18n } from '../../../../shared/i18n/useScopedI18n';
import { Snapshot } from '../components/Snapshot';
import { ZoneEditor } from '../zones/ZoneEditor';
import { AdvancedTab } from './tabs/AdvancedTab';
import { AudioTab } from './tabs/AudioTab';
import { DetectionTab } from './tabs/DetectionTab';
import { GeneralTab } from './tabs/GeneralTab';
import { ImageTab } from './tabs/ImageTab';
import { RecordingTab } from './tabs/RecordingTab';
import type { TabProps, Translate } from './tabs/shared';
import { TABS, type TabId } from './types';
import { Badge } from './ui';
import { useProfile } from './useProfile';

interface Props {
  readonly sourceId: string;
  readonly name: string;
  readonly onClose: () => void;
}

export function CameraDetail({ sourceId, name, onClose }: Props) {
  const { t: scoped } = useScopedI18n('subapps/videosorveglianza/telecamere/detail');
  const t: Translate = (key, vars) => scoped(key, vars);
  const state = useProfile(sourceId);
  const [tab, setTab] = useState<TabId>('general');

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        onClose();
      }
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [onClose]);

  const { profile, draft } = state;
  const errorKey = `err_${state.error.replace(/[^a-z0-9]+/gi, '_')}`;
  const translated = t(errorKey);
  const message = translated === errorKey ? t('err_generic') : translated;

  const tabProps: TabProps | null =
    profile && draft ? { profile, draft, t, setOption: state.setOption, setRecord: state.setRecord, setAudio: state.setAudio } : null;

  return (
    <div className="fixed inset-0 z-50 flex justify-end bg-black/50 backdrop-blur-sm" role="dialog" aria-modal="true" aria-label={name}>
      <div className="flex h-full w-full max-w-4xl flex-col bg-surface text-on-surface shadow-2xl">
        <header className="flex flex-col gap-3 border-b border-outline-variant/40 p-4 sm:flex-row sm:items-center">
          <div className="w-full sm:w-56 sm:shrink-0">
            <Snapshot sourceId={sourceId} name={name} offlineLabel={t('offline')} liveLabel={t('live')} isRecording={profile?.record.recording} />
          </div>
          <div className="min-w-0 flex-1">
            <h2 className="truncate text-lg font-bold tracking-tight">{draft?.options.alias || name}</h2>
            <div className="mt-1 flex flex-wrap gap-2">
              {profile && <Badge tone={profile.record.recording ? 'ok' : 'off'}>{profile.record.recording ? t('rec_on') : t('rec_off')}</Badge>}
              {profile && <Badge tone={profile.audio.allowed ? 'ok' : 'off'}>{profile.audio.allowed ? t('audio_active') : t('audio_inactive')}</Badge>}
              {draft && <Badge tone="off">{t(`mode_${draft.options.record_mode}`)}</Badge>}
            </div>
          </div>
          <button
            type="button"
            onClick={onClose}
            aria-label={t('close')}
            className="self-start rounded-xl border border-outline-variant bg-surface-container p-2 text-on-surface hover:bg-surface-container-high"
          >
            <X className="h-4 w-4" />
          </button>
        </header>

        <nav role="tablist" aria-label={t('tabs')} className="flex gap-1 overflow-x-auto border-b border-outline-variant/40 px-3 py-2">
          {TABS.map((id) => (
            <button
              key={id}
              type="button"
              role="tab"
              aria-selected={id === tab}
              onClick={() => setTab(id)}
              className={`whitespace-nowrap rounded-xl px-3 py-1.5 text-xs font-semibold transition-colors ${
                id === tab ? 'bg-primary text-on-primary' : 'text-on-surface-variant hover:bg-surface-container-high'
              }`}
            >
              {t(`tab_${id}`)}
            </button>
          ))}
        </nav>

        <div className="min-h-0 flex-1 overflow-y-auto p-4">
          {!tabProps && !state.error && <p className="text-sm text-on-surface-variant">{t('loading')}</p>}
          {!tabProps && state.error && <p role="alert" className="text-sm text-error">{message}</p>}
          {tabProps && tab === 'general' && <GeneralTab {...tabProps} />}
          {tabProps && tab === 'recording' && <RecordingTab {...tabProps} />}
          {tabProps && tab === 'audio' && <AudioTab {...tabProps} />}
          {tabProps && tab === 'detection' && <DetectionTab {...tabProps} />}
          {tabProps && tab === 'image' && <ImageTab {...tabProps} />}
          {tabProps && tab === 'zones' && <ZoneEditor sourceId={sourceId} name={name} />}
          {tabProps && tab === 'advanced' && <AdvancedTab {...tabProps} />}
        </div>

        <footer className="flex flex-wrap items-center gap-2 border-t border-outline-variant/40 bg-surface-container p-3">
          <button
            type="button"
            onClick={() => void state.save()}
            disabled={!state.dirty || state.busy}
            className="flex items-center gap-1.5 rounded-xl bg-primary px-4 py-2 text-xs font-bold text-on-primary disabled:opacity-50"
          >
            <Save className="h-3.5 w-3.5" />
            {t('save')}
          </button>
          <button
            type="button"
            onClick={state.reset}
            disabled={!state.dirty || state.busy}
            className="flex items-center gap-1.5 rounded-xl border border-outline-variant bg-surface-container-high px-3 py-2 text-xs font-semibold disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            {t('discard')}
          </button>
          {state.dirty && <span className="text-xs text-amber-500">{t('unsaved')}</span>}
          {state.saved && !state.dirty && <span role="status" className="text-xs text-emerald-500">{t('saved')}</span>}
          {profile && state.error && <span role="alert" className="text-xs text-error">{message}</span>}
        </footer>
      </div>
    </div>
  );
}
