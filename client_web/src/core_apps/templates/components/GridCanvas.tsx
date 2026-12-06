import React, { useRef, useState } from 'react';
import { Area, CORE, Side, addZone, fits } from '../data/templateApi';

type Translate = (key: string, params?: Record<string, string | number>) => string;
type Rect = Omit<Area, 'id'>;

interface Props {
  readonly side: Side;
  readonly selected: string;
  readonly aspect: string;
  readonly t: Translate;
  readonly onSelect: (id: string) => void;
  readonly onChange: (side: Side) => void;
  readonly renderZone: (id: string) => React.ReactNode;
  readonly zoneProps: (id: string) => React.HTMLAttributes<HTMLElement>;
  readonly highlight: string | null;
}

const pct = (value: number, total: number) => `${(value / total) * 100}%`;

export const GridCanvas: React.FC<Props> = ({ side, selected, aspect, t, onSelect, onChange, renderZone, zoneProps, highlight }) => {
  const layer = useRef<HTMLDivElement>(null);
  const [anchor, setAnchor] = useState<{ x: number; y: number } | null>(null);
  const [draft, setDraft] = useState<Rect | null>(null);
  const { c, r } = side.grid;

  const cellAt = (event: React.PointerEvent) => {
    const box = layer.current?.getBoundingClientRect();
    if (!box) return null;
    const x = Math.min(c - 1, Math.max(0, Math.floor(((event.clientX - box.left) / box.width) * c)));
    const y = Math.min(r - 1, Math.max(0, Math.floor(((event.clientY - box.top) / box.height) * r)));
    return { x, y };
  };
  const span = (from: { x: number; y: number }, to: { x: number; y: number }): Rect => ({
    x: Math.min(from.x, to.x),
    y: Math.min(from.y, to.y),
    w: Math.abs(from.x - to.x) + 1,
    h: Math.abs(from.y - to.y) + 1,
  });

  const finish = () => {
    if (draft && fits(side, draft)) {
      const added = addZone(side, draft);
      if (added) {
        onChange(added.side);
        onSelect(added.id);
      }
    }
    setAnchor(null);
    setDraft(null);
  };

  return (
    <div className="relative mx-auto w-full" style={{ aspectRatio: aspect, maxWidth: aspect === '16 / 9' ? '56rem' : '20rem' }}>
      <div
        ref={layer}
        role="presentation"
        aria-label={t('grid_draw_hint')}
        className="absolute inset-0 touch-none rounded-xl border border-slate-700 bg-slate-950/60"
        style={{
          backgroundImage: 'linear-gradient(to right, rgba(148,163,184,.18) 1px, transparent 1px), linear-gradient(to bottom, rgba(148,163,184,.18) 1px, transparent 1px)',
          backgroundSize: `${100 / c}% ${100 / r}%`,
          cursor: 'crosshair',
        }}
        onPointerDown={(event) => {
          const cell = cellAt(event);
          if (!cell) return;
          event.currentTarget.setPointerCapture(event.pointerId);
          setAnchor(cell);
          setDraft({ ...cell, w: 1, h: 1 });
        }}
        onPointerMove={(event) => {
          const cell = cellAt(event);
          if (anchor && cell) setDraft(span(anchor, cell));
        }}
        onPointerUp={finish}
        onPointerCancel={() => {
          setAnchor(null);
          setDraft(null);
        }}
      >
        {draft && (
          <div
            className={`pointer-events-none absolute rounded-lg border-2 ${fits(side, draft) ? 'border-cyan-300 bg-cyan-300/20' : 'border-red-400 bg-red-400/20'}`}
            style={{ left: pct(draft.x, c), top: pct(draft.y, r), width: pct(draft.w, c), height: pct(draft.h, r) }}
          />
        )}
      </div>
      {side.areas.map((area) => {
        const core = area.id === CORE;
        const active = selected === area.id;
        return (
          <section
            key={area.id}
            {...(core ? {} : zoneProps(area.id))}
            className={`absolute flex min-h-0 flex-col gap-1 overflow-hidden rounded-xl border p-1.5 transition ${
              core ? 'border-dashed border-cyan-400/50 bg-cyan-400/5' : active ? 'border-cyan-400 bg-slate-900/90' : highlight === area.id ? 'border-cyan-400 bg-cyan-400/10' : 'border-slate-600 bg-slate-900/80'
            }`}
            style={{ left: `calc(${pct(area.x, c)} + 2px)`, top: `calc(${pct(area.y, r)} + 2px)`, width: `calc(${pct(area.w, c)} - 4px)`, height: `calc(${pct(area.h, r)} - 4px)` }}
          >
            <button
              type="button"
              aria-pressed={active}
              onClick={() => onSelect(active ? '' : area.id)}
              className="min-h-[1.5rem] text-left text-[10px] font-semibold uppercase tracking-widest text-cyan-200 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
            >
              {core ? t('layout_core') : t(`zone_${area.id}`)}
            </button>
            {!core && <ul className="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto">{renderZone(area.id)}</ul>}
          </section>
        );
      })}
    </div>
  );
};
