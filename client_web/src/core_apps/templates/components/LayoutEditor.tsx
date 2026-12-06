import React, { useState } from 'react';
import { CATEGORIES, CORE, Category, DEVICES, Device, Layout, MODES, PRESETS, Side, WidgetInfo, applyPreset, defaultLayout, moveCategory, setMode, setOverride, zoneOf } from '../data/templateApi';
import { AreaInspector } from './AreaInspector';
import { CategoryChip } from './CategoryChip';
import { GridCanvas } from './GridCanvas';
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
  const [area, setArea] = useState('');
  const [over, setOver] = useState<string | null>(null);
  const side = layout[device];
  const zones = side.areas.filter((a) => a.id !== CORE).map((a) => a.id);

  const update = (next: Side) => onChange({ ...layout, [device]: next });
  const place = (category: Category, zone: string, index?: number) => update(moveCategory(side, category, zone === HIDDEN ? null : zone, index));
  const hidden = CATEGORIES.filter((c) => !zoneOf(side, c));
  const mode = (category: Category) => side.zones[zoneOf(side, category)]?.find((i) => i.c === category)?.m ?? 'std';

  const zoneProps = (zone: string) => ({
    onDragOver: (event: React.DragEvent) => {
      if (event.dataTransfer.types.includes(DRAG_TYPE)) {
        event.preventDefault();
        setOver(zone);
      }
    },
    onDragLeave: () => setOver((cur) => (cur === zone ? null : cur)),
    onDrop: (event: React.DragEvent) => {
      event.preventDefault();
      setOver(null);
      const value = event.dataTransfer.getData(DRAG_TYPE);
      if (isCategory(value)) place(value, zone);
    },
  });

  const shift = (category: Category, zone: string, delta: number) => {
    const list = side.zones[zone] ?? [];
    const at = list.findIndex((i) => i.c === category);
    const to = at + delta;
    if (at >= 0 && to >= 0 && to < list.length) update(moveCategory(side, category, zone, to));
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
      onShift={(d) => shift(category, zone, d)}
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
              onClick={() => {
                setDevice(d);
                setArea('');
              }}
              className={`min-h-[2.5rem] rounded-lg px-4 text-sm transition focus-visible:ring-2 focus-visible:ring-cyan-400/40 ${d === device ? 'bg-cyan-400 font-semibold text-slate-950' : 'text-slate-300'}`}
            >
              {t(`layout_${d}`)}
            </button>
          ))}
        </div>
        <label className="flex items-center gap-2 text-sm text-on-surface-variant">
          {t('layout_start_from')}
          <select
            value=""
            onChange={(e) => e.target.value && update(applyPreset(device, side, e.target.value))}
            className="min-h-[2.5rem] rounded-xl border border-slate-700 bg-slate-950/70 px-3 text-sm text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
          >
            <option value="">{t('layout_pick_scheme')}</option>
            {Object.keys(PRESETS[device]).map((p) => (
              <option key={p} value={p}>
                {t(`preset_${p}`)}
              </option>
            ))}
          </select>
        </label>
        <button type="button" onClick={() => onChange(defaultLayout())} className="ml-auto min-h-[2.5rem] rounded-xl border border-slate-700 px-3 text-sm text-slate-300 focus-visible:ring-2 focus-visible:ring-cyan-400/40">
          {t('layout_reset')}
        </button>
      </div>
      <GridCanvas
        side={side}
        selected={area}
        aspect={device === 'desktop' ? '16 / 9' : '9 / 16'}
        t={t}
        onSelect={setArea}
        onChange={update}
        zoneProps={zoneProps}
        highlight={over}
        renderZone={(id) => side.zones[id]?.map((i) => chip(i.c, id))}
      />
      <AreaInspector device={device} side={side} selected={area} t={t} onSelect={setArea} onChange={update} />
      <p className="text-xs text-on-surface-variant">{t('layout_drag_hint')}</p>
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
