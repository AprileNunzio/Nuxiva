import { Card, Select, Toggle } from '../ui';
import type { TabProps } from './shared';

const ROTATIONS = [0, 90, 180, 270] as const;
const RATES = [0, 2, 5, 10, 15, 25] as const;
const WIDTHS = [0, 320, 480, 640, 960, 1280, 1920] as const;

export function ImageTab({ draft, t, setOption }: TabProps) {
  const { options } = draft;
  return (
    <div className="os-tiles [--tile-min:20rem] [--tile-gap:1rem]">
      <Card title={t('image_orientation')}>
        <Select label={t('rotate')} value={options.rotate} onChange={(v) => setOption('rotate', v)} options={ROTATIONS.map((v) => ({ value: v, label: `${v}°` }))} />
        <Toggle label={t('mirror')} hint={t('mirror_hint')} checked={options.mirror} onChange={(v) => setOption('mirror', v)} />
      </Card>
      <Card title={t('image_quality')} hint={t('image_quality_hint')}>
        <Select label={t('fps')} value={options.fps} onChange={(v) => setOption('fps', v)} options={RATES.map((v) => ({ value: v, label: v === 0 ? t('auto') : String(v) }))} />
        <Select label={t('width')} value={options.width} onChange={(v) => setOption('width', v)} options={WIDTHS.map((v) => ({ value: v, label: v === 0 ? t('auto') : `${v} px` }))} />
      </Card>
    </div>
  );
}
