import { Badge, Card, Choice, Select, Toggle } from '../ui';
import { minutesLabel, type TabProps } from './shared';

export function RecordingTab({ draft, profile, t, setOption, setRecord }: TabProps) {
  const { options, record } = draft;
  const locked = !profile.record.available;
  return (
    <div className="flex flex-col gap-4">
      <Card title={t('rec_state')} hint={locked ? profile.record.reason : undefined}>
        <div className="flex flex-wrap items-center gap-2">
          <Badge tone={profile.record.recording ? 'ok' : 'off'}>{profile.record.recording ? t('rec_on') : t('rec_off')}</Badge>
          <Badge tone="off">{t(`engine_${profile.engine.engine}`)}</Badge>
          <Badge tone={profile.engine.state === 'recording' ? 'ok' : 'warn'}>{t(`state_${profile.engine.state}`)}</Badge>
        </div>
        <Toggle label={t('rec_record')} hint={t('rec_record_hint')} checked={record.record} disabled={locked} onChange={(v) => setRecord({ record: v })} />
        <Toggle label={t('rec_consent')} hint={t('rec_consent_hint')} checked={record.consent} disabled={locked} onChange={(v) => setRecord({ consent: v })} />
      </Card>
      <Card title={t('rec_mode')}>
        <Choice
          value={options.record_mode}
          onChange={(v) => setOption('record_mode', v)}
          options={[
            { value: 'events', title: t('mode_events'), text: t('mode_events_hint') },
            { value: 'continuous', title: t('mode_continuous'), text: t('mode_continuous_hint') },
          ]}
        />
        {options.record_mode === 'events' ? (
          <Select
            label={t('rec_buffer')}
            value={options.buffer_min}
            disabled={locked}
            onChange={(v) => setOption('buffer_min', v)}
            options={profile.choices.buffers.map((m) => ({ value: m, label: minutesLabel(t, m) }))}
          />
        ) : (
          <Select
            label={t('rec_retention')}
            value={record.retention_min}
            disabled={locked}
            onChange={(v) => setRecord({ retention_min: v })}
            options={profile.choices.retentions.map((m) => ({ value: m, label: minutesLabel(t, m) }))}
          />
        )}
      </Card>
      <Card title={t('rec_photos')}>
        <Toggle label={t('photo_on_motion')} hint={t('photo_on_motion_hint')} checked={options.photo_on_motion} onChange={(v) => setOption('photo_on_motion', v)} />
      </Card>
    </div>
  );
}
