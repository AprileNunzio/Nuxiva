import React from 'react';
import { Category, MODES, Mode } from '../data/templateApi';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly category: Category;
  readonly zone: string;
  readonly zones: readonly string[];
  readonly mode: Mode;
  readonly selected: boolean;
  readonly dragType: string;
  readonly t: Translate;
  readonly onSelect: () => void;
  readonly onMode: (mode: Mode) => void;
  readonly onMove: (zone: string) => void;
  readonly onShift: (delta: number) => void;
}

const HIDDEN = '__hidden';

export const CategoryChip: React.FC<Props> = ({ category, zone, zones, mode, selected, dragType, t, onSelect, onMode, onMove, onShift }) => {
  const placed = zone !== HIDDEN;
  return (
    <li
      draggable
      onDragStart={(event) => {
        event.dataTransfer.setData(dragType, category);
        event.dataTransfer.effectAllowed = 'move';
      }}
      className={`flex cursor-grab flex-col gap-1.5 rounded-lg border px-2 py-1.5 active:cursor-grabbing ${selected ? 'border-cyan-400 bg-cyan-400/10' : 'border-slate-700 bg-slate-950/70'}`}
    >
      <div className="flex items-center gap-1">
        <button type="button" aria-expanded={selected} onClick={onSelect} className="min-h-[2rem] flex-1 text-left text-xs font-semibold text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40">
          {t(`cat_${category}`)}
        </button>
        {placed && (
          <>
            <button type="button" aria-label={t('layout_up')} onClick={() => onShift(-1)} className="min-h-[2rem] min-w-[2rem] rounded text-slate-300 focus-visible:ring-2 focus-visible:ring-cyan-400/40">
              ↑
            </button>
            <button type="button" aria-label={t('layout_down')} onClick={() => onShift(1)} className="min-h-[2rem] min-w-[2rem] rounded text-slate-300 focus-visible:ring-2 focus-visible:ring-cyan-400/40">
              ↓
            </button>
          </>
        )}
      </div>
      {selected && (
        <div className="flex flex-col gap-1.5">
          {placed && (
            <div role="radiogroup" aria-label={t('layout_mode')} className="grid grid-cols-3 gap-1">
              {MODES.map((m) => (
                <button
                  key={m}
                  type="button"
                  role="radio"
                  aria-checked={m === mode}
                  onClick={() => onMode(m)}
                  className={`min-h-[2rem] rounded text-[11px] focus-visible:ring-2 focus-visible:ring-cyan-400/40 ${m === mode ? 'bg-cyan-400 font-semibold text-slate-950' : 'bg-slate-800 text-slate-300'}`}
                >
                  {t(`mode_${m}`)}
                </button>
              ))}
            </div>
          )}
          <select
            aria-label={t('layout_move_to')}
            value={zone}
            onChange={(e) => onMove(e.target.value)}
            className="min-h-[2rem] rounded border border-slate-700 bg-slate-950 px-1 text-xs text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40"
          >
            {zones.map((z) => (
              <option key={z} value={z}>
                {t(`zone_${z}`)}
              </option>
            ))}
            <option value={HIDDEN}>{t('layout_hide')}</option>
          </select>
        </div>
      )}
    </li>
  );
};
