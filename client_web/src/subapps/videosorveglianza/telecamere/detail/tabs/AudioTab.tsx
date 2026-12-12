import { Badge, Card, Toggle } from '../ui';
import type { TabProps } from './shared';

export function AudioTab({ draft, profile, t, setOption, setAudio }: TabProps) {
  const { options, audioRecord } = draft;
  const audio = profile.audio;
  return (
    <div className="os-tiles [--tile-min:20rem] [--tile-gap:1rem]">
      <Card title={t('audio_record_title')} hint={audio.available ? undefined : t('audio_unavailable')}>
        <div className="flex flex-wrap gap-2">
          <Badge tone={audio.allowed ? 'ok' : 'off'}>{audio.allowed ? t('audio_active') : t('audio_inactive')}</Badge>
          {audio.private && <Badge tone="warn">{t('audio_private')}</Badge>}
        </div>
        <Toggle label={t('audio_record')} hint={t('audio_record_hint')} checked={audioRecord} disabled={!audio.available} onChange={setAudio} />
      </Card>
      <Card title={t('audio_analysis')}>
        <Toggle label={t('audio_listen')} hint={t('audio_listen_hint')} checked={options.listen} onChange={(v) => setOption('listen', v)} />
        <Toggle label={t('audio_transcript')} hint={t('audio_transcript_hint')} checked={options.audio_transcript} onChange={(v) => setOption('audio_transcript', v)} />
      </Card>
      <Card title={t('diary_title')}>
        <Toggle label={t('diary')} hint={t('diary_hint')} checked={options.diary} onChange={(v) => setOption('diary', v)} />
      </Card>
    </div>
  );
}
