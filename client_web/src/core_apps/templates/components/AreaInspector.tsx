import React from 'react';
import { Area, CORE, GRID_LIMITS, Device, MAX_AREAS, Side, addZone, makeCore, removeZone, resizeGrid, updateArea } from '../data/templateApi';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly device: Device;
  readonly side: Side;
  readonly selected: string;
  readonly t: Translate;
  readonly onSelect: (id: string) => void;
  readonly onChange: (side: Side) => void;
}

const field = 'min-h-[2.25rem] w-16 rounded border border-slate-700 bg-slate-950 px-2 text-sm text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40';
const action = 'min-h-[2.25rem] rounded-lg border border-slate-700 px-3 text-xs text-slate-200 transition disabled:opacity-40 focus-visible:ring-2 focus-visible:ring-cyan-400/40';

export const AreaInspector: React.FC<Props> = ({ device, side, selected, t, onSelect, onChange }) => {
  const area = side.areas.find((a) => a.id === selected);
  const limits = GRID_LIMITS[device];
  const rectOf = (a: Area) => ({ x: a.x, y: a.y, w: a.w, h: a.h });

  const addFree = () => {
    for (const size of [[2, 2], [1, 1]]) {
      for (let y = 0; y + size[1] <= side.grid.r; y += 1) {
        for (let x = 0; x + size[0] <= side.grid.c; x += 1) {
          const added = addZone(side, { x, y, w: size[0], h: size[1] });
          if (added) {
            onChange(added.side);
            onSelect(added.id);
            return;
          }
        }
      }
    }
  };

  const number = (label: string, key: 'x' | 'y' | 'w' | 'h', current: Area) => (
    <label className="flex flex-col gap-1 text-xs text-on-surface-variant">
      {label}
      <input
        type="number"
        min={key === 'w' || key === 'h' ? 1 : 0}
        max={key === 'x' || key === 'w' ? side.grid.c : side.grid.r}
        value={current[key]}
        onChange={(e) => {
          const value = Number.parseInt(e.target.value, 10);
          if (Number.isInteger(value)) onChange(updateArea(side, current.id, { ...rectOf(current), [key]: value }));
        }}
        className={field}
      />
    </label>
  );

  return (
    <div className="flex flex-col gap-3 rounded-xl bg-slate-900/60 p-3">
      <div className="flex flex-wrap items-end gap-3">
        <label className="flex flex-col gap-1 text-xs text-on-surface-variant">
          {t('grid_cols')}
          <input type="number" min={limits.c[0]} max={limits.c[1]} value={side.grid.c} onChange={(e) => onChange(resizeGrid(device, side, Number.parseInt(e.target.value, 10) || side.grid.c, side.grid.r))} className={field} />
        </label>
        <label className="flex flex-col gap-1 text-xs text-on-surface-variant">
          {t('grid_rows')}
          <input type="number" min={limits.r[0]} max={limits.r[1]} value={side.grid.r} onChange={(e) => onChange(resizeGrid(device, side, side.grid.c, Number.parseInt(e.target.value, 10) || side.grid.r))} className={field} />
        </label>
        <button type="button" disabled={side.areas.length >= MAX_AREAS} onClick={addFree} className={action}>
          {t('grid_add')}
        </button>
        <p className="min-w-[10rem] flex-1 text-xs text-on-surface-variant">{t('grid_draw_hint')}</p>
      </div>
      {area && (
        <div className="flex flex-wrap items-end gap-3 border-t border-slate-800 pt-3">
          <span className="self-center text-xs font-semibold uppercase tracking-widest text-cyan-200">{area.id === CORE ? t('layout_core') : t(`zone_${area.id}`)}</span>
          {number('X', 'x', area)}
          {number('Y', 'y', area)}
          {number(t('grid_w'), 'w', area)}
          {number(t('grid_h'), 'h', area)}
          {area.id !== CORE && (
            <>
              <button type="button" onClick={() => onChange(makeCore(side, area.id))} className={action}>
                {t('grid_make_core')}
              </button>
              <button
                type="button"
                onClick={() => {
                  onChange(removeZone(side, area.id));
                  onSelect('');
                }}
                className={action}
              >
                {t('grid_remove')}
              </button>
            </>
          )}
        </div>
      )}
    </div>
  );
};
