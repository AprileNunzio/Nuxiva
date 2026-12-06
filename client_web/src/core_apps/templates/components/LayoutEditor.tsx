import React, { useState } from 'react';
import {
  CATEGORIES,
  Category,
  DEVICES,
  Device,
  Layout,
  MODES,
  Mode,
  PREVIEW,
  PRESETS,
  Side,
  WidgetInfo,
  defaultLayout,
  moveCategory,
  setMode,
  setOverride,
  switchPreset,
  zoneOf,
} from '../data/templateApi';
import { CategoryChip } from './CategoryChip';
import { WidgetOverrides } from './WidgetOverrides';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly layout: Layout;
  readonly widgets: readonly WidgetInfo[];
  readonly onChange: (layout: Layout) => void;
  readonly t: Translate;
}

const HIDDEN = '__hidden';
const DRAG_TYPE = 'application/x-nuxiva-category';
const isCategory = (v: string): v is Category => (CATEGORIES as readonly string[]).includes(v);

export const LayoutEditor: React.FC<Props> = ({ layout, widgets, onChange, t }) => {
  const [device, setDevice] = useState<Device>('desktop');
  const [selected, setSelected] = useState<Category | null>(null);
  const [over, setOver] = useState<string | null>(null);
  const side = layout[device];
  const zones = PRESETS[device][side.preset];

  const update = (next: Side) => onChange({ ...layout, [device]: next });
  const place = (category: Category, zone: string, index?: number) => update(moveCategory(side, category, zone === HIDDEN ? null : zone, index));
  const hidden = CATEGORIES.filter((c) => !zoneOf(side, c));

  const dropOn = (zone: string) => (event: React.DragEvent) => {
    event.preventDefault();
    setOver(null);
    const value = event.dataTransfer.getData(DRAG_TYPE);
    if (isCategory(value)) place(value, zone);
  };
  const zoneProps = (zone: string) => ({
    onDragOver: (event: React.DragEvent) => {
      if (event.dataTransfer.types.includes(DRAG_TYPE)) {
        event.preventDefault();
        setOver(zone);
      }
    },
    onDragLeave: () => setOver((cur) => (cur === zone ? null : cur)),
    onDrop: dropOn(zone),
  });
  const mode = (category: Category): Mode => side.zones[zoneOf(side, category)]?.find((i) => i.c === category)?.m ?? 'std';

  const move = (category: Category, zone: string, delta: number) => {
    const list = side.zones[zone] ?? [];
    const at = list.findIndex((i) => i.c === category);
    const to = at + delta;
    if (at < 0 || to < 0 || to >= list.length) return;
    update(moveCategory(side, category, zone, to));
  };

  const chip = (category: Category, zone: string) => (
    <CategoryChip
      key={category}
      category={category}
      zone={zone}
      zones={zones}
      mode={mode(category)}
      selected={selected === category}
      dragType={DRAG_TYPE}
      t={t}
      onSelect={() => setSelected(selected === category ? null : category)}
      onMode={(m) => update(setMode(side, category, m))}
      onMove={(z) => place(category, z)}
      onShift={(d) => move(category, zone, d)}
    />
  );

  return (
    <div className="flex flex-col gap-4 rounded-xl border border-slate-800 bg-slate-950/40 p-3 sm:p-4">
      <div className="flex flex-wrap items-center gap-3">
        <div role="tablist" aria-label={t('layout_device')} className="inline-flex rounded-xl bg-slate-900 p-1">
          {DEVICES.map((d) => (
            <button
              key={d}
              type="button"
              role="tab"
              aria-selected={d === device}
              onClick={() => setDevice(d)}
              className={`min-h-[2.5rem] rounded-lg px-4 text-sm transition focus-visible:ring-2 focus-visible:ring-cyan-400/40 ${d === device ? 'bg-cyan-400 font-semibold text-slate-950' : 'text-slate-300'}`}
            >
              {t(`layout_${d}`)}
            </button>
          ))}
        </div>
        <label className="flex items-center gap-2 text-sm text-on-surface-variant">
          {t('layout_scheme')}
          <select
            value={side.preset}
            onChange={(e) => update(switchPreset(device, side, e.target.value))}
            className="min-h-[2.5rem] rounded-xl border border-slate-700 bg-slate-950/70 px-3 text-sm text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
          >
            {Object.keys(PRESETS[device]).map((p) => (
              <option key={p} value={p}>
                {t(`preset_${p}`)}
              </option>
            ))}
          </select>
        </label>
        <button
          type="button"
          onClick={() => onChange(defaultLayout())}
          className="ml-auto min-h-[2.5rem] rounded-xl border border-slate-700 px-3 text-sm text-slate-300 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
        >
          {t('layout_reset')}
        </button>
      </div>
      <p className="text-xs text-on-surface-variant">{t('layout_drag_hint')}</p>
      <div
        className={`grid gap-2 ${device === 'desktop' ? 'mx-auto w-full max-w-4xl aspect-video' : 'mx-auto w-full max-w-xs aspect-[9/16]'}`}
        style={{ gridTemplateColumns: device === 'desktop' ? '1fr 1.4fr 1fr' : '1fr', gridTemplateRows: device === 'desktop' ? '1fr 1.2fr 1fr' : '1fr 1.1fr 1.2fr' }}
      >
        <div
          className="flex items-center justify-center rounded-xl border border-dashed border-cyan-400/40 text-xs uppercase tracking-widest text-cyan-300/80"
          style={{ gridArea: device === 'desktop' ? (side.preset === 'pannello' ? '1 / 1 / 4 / 2' : side.preset === 'griglia' ? '1 / 2 / 2 / 3' : '2 / 2 / 3 / 3') : '1 / 1 / 2 / 2' }}
        >
          {t('layout_core')}
        </div>
        {zones.map((zone) => (
          <ul
            key={zone}
            {...zoneProps(zone)}
            aria-label={t(`zone_${zone}`)}
            className={`flex min-h-0 flex-col gap-1.5 overflow-y-auto rounded-xl border p-2 transition ${over === zone ? 'border-cyan-400 bg-cyan-400/10' : 'border-slate-700 bg-slate-900/50'}`}
            style={{ gridArea: PREVIEW[side.preset][zone] }}
          >
            <li className="text-[10px] font-semibold uppercase tracking-widest text-on-surface-variant">{t(`zone_${zone}`)}</li>
            {side.zones[zone].map((i) => chip(i.c, zone))}
          </ul>
        ))}
      </div>
      <ul
        {...zoneProps(HIDDEN)}
        aria-label={t('layout_hidden')}
        className={`flex min-h-[3.5rem] flex-wrap gap-2 rounded-xl border border-dashed p-2 transition ${over === HIDDEN ? 'border-cyan-400 bg-cyan-400/10' : 'border-slate-700'}`}
      >
        <li className="w-full text-[10px] font-semibold uppercase tracking-widest text-on-surface-variant">{t('layout_hidden')}</li>
        {hidden.map((c) => chip(c, HIDDEN))}
      </ul>
      {selected && <WidgetOverrides side={side} category={selected} widgets={widgets} zones={zones} modes={MODES} t={t} onChange={(id, patch) => update(setOverride(side, id, patch))} />}
    </div>
  );
};
