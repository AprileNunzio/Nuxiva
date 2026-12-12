import { Card, TextField, Toggle } from '../ui';
import type { TabProps } from './shared';

export function GeneralTab({ draft, profile, t, setOption, setRecord }: TabProps) {
  const { options, record } = draft;
  return (
    <div className="os-tiles [--tile-min:20rem] [--tile-gap:1rem]">
      <Card title={t('general_identity')}>
        <TextField label={t('alias')} value={options.alias} max={40} onChange={(v) => setOption('alias', v)} />
        <TextField label={t('room')} value={options.room} max={40} onChange={(v) => setOption('room', v)} />
      </Card>
      <Card title={t('general_visibility')}>
        <Toggle label={t('enabled')} hint={t('enabled_hint')} checked={record.enabled} disabled={!profile.record.available} onChange={(v) => setRecord({ enabled: v })} />
        <Toggle label={t('favorite')} hint={t('favorite_hint')} checked={options.favorite} onChange={(v) => setOption('favorite', v)} />
        <Toggle label={t('hidden')} hint={t('hidden_hint')} checked={options.hidden} onChange={(v) => setOption('hidden', v)} />
      </Card>
    </div>
  );
}
