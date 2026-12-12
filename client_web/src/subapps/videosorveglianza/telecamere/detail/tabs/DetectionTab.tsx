import { Card, Toggle } from '../ui';
import type { TabProps } from './shared';

export function DetectionTab({ draft, profile, t, setOption }: TabProps) {
  const { options } = draft;
  const active = new Set(options.detectors);
  const toggle = (kind: string) => {
    const next = new Set(active);
    if (next.has(kind)) {
      next.delete(kind);
    } else {
      next.add(kind);
    }
    setOption('detectors', profile.choices.detectors.filter((d) => next.has(d)));
  };
  return (
    <div className="flex flex-col gap-4">
      <Card title={t('motion_title')}>
        <Toggle label={t('motion')} hint={t('motion_hint')} checked={options.motion} onChange={(v) => setOption('motion', v)} />
        <label className="flex flex-col gap-1 text-xs font-medium text-on-surface-variant">
          {t('sensitivity', { n: options.sensitivity })}
          <input
            type="range"
            min={1}
            max={10}
            step={1}
            value={options.sensitivity}
            disabled={!options.motion}
            onChange={(event) => setOption('sensitivity', Number(event.target.value))}
            className="w-full accent-primary"
          />
        </label>
      </Card>
      <Card title={t('detectors_title')} hint={t('detectors_hint')}>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-3 lg:grid-cols-4">
          {profile.choices.detectors.map((kind) => (
            <button
              key={kind}
              type="button"
              aria-pressed={active.has(kind)}
              onClick={() => toggle(kind)}
              className={`rounded-xl border px-3 py-2 text-xs font-semibold transition-colors ${
                active.has(kind) ? 'border-primary bg-primary/10 text-primary' : 'border-outline-variant bg-surface-container-high text-on-surface-variant'
              }`}
            >
              {t(`det_${kind}`)}
            </button>
          ))}
        </div>
      </Card>
      <Card title={t('widget_title')}>
        <Toggle label={t('auto_widget')} hint={t('auto_widget_hint')} checked={options.auto_widget} onChange={(v) => setOption('auto_widget', v)} />
      </Card>
    </div>
  );
}
