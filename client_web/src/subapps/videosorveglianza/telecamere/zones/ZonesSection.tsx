import { useEffect, useState } from 'react';
import { useScopedI18n } from '../../../../shared/i18n/useScopedI18n';
import { ZoneEditor } from './ZoneEditor';

interface Props {
  readonly feeds: readonly { readonly id: string; readonly name: string }[];
}

export function ZonesSection({ feeds }: Props) {
  const { t } = useScopedI18n('subapps/videosorveglianza/telecamere/zones');
  const [selected, setSelected] = useState('');

  useEffect(() => {
    if (!feeds.some((feed) => feed.id === selected)) {
      setSelected(feeds[0]?.id ?? '');
    }
  }, [feeds, selected]);

  const current = feeds.find((feed) => feed.id === selected);
  if (!current) {
    return null;
  }

  return (
    <div className="mb-6 flex flex-col gap-3">
      <label className="flex flex-col gap-1 text-xs text-on-surface-variant">
        {t('camera')}
        <select
          value={selected}
          onChange={(event) => setSelected(event.target.value)}
          className="w-full max-w-xs rounded-xl border border-outline-variant bg-surface-container-high px-3 py-2 text-sm text-on-surface outline-none focus:border-primary"
        >
          {feeds.map((feed) => (
            <option key={feed.id} value={feed.id}>
              {feed.name}
            </option>
          ))}
        </select>
      </label>
      <ZoneEditor key={current.id} sourceId={current.id} name={current.name} />
    </div>
  );
}
