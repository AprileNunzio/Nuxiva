import { Badge, Card } from '../ui';
import type { TabProps } from './shared';

function kindLabel(t: TabProps['t'], kind: string): string {
  const label = t(`det_${kind}`);
  return label.startsWith('det_') ? kind : label;
}

export function AdvancedTab({ profile, t }: TabProps) {
  return (
    <div className="os-tiles [--tile-min:20rem] [--tile-gap:1rem]">
      <Card title={t('adv_info')}>
        <dl className="grid grid-cols-[auto,1fr] gap-x-4 gap-y-1 text-xs">
          <dt className="text-on-surface-variant">{t('adv_id')}</dt>
          <dd className="break-all font-mono text-on-surface">{profile.id}</dd>
          <dt className="text-on-surface-variant">{t('adv_kind')}</dt>
          <dd className="text-on-surface">{profile.kind}</dd>
          <dt className="text-on-surface-variant">{t('adv_engine')}</dt>
          <dd className="text-on-surface">{t(`engine_${profile.engine.engine}`)}</dd>
        </dl>
      </Card>
      <Card title={t('adv_events')}>
        {profile.recent.length === 0 ? (
          <p className="text-xs text-on-surface-variant">{t('adv_no_events')}</p>
        ) : (
          <ul className="flex flex-col gap-1.5">
            {profile.recent.map((event, index) => (
              <li key={`${event.at}-${index}`} className="flex items-start gap-2 text-xs">
                <Badge tone="off">{kindLabel(t, event.kind)}</Badge>
                <span className="min-w-0 break-words text-on-surface">{event.text}</span>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
