import React from 'react';
import { Category, Mode, Override, Side, WidgetInfo } from '../data/templateApi';

type Translate = (key: string, params?: Record<string, string | number>) => string;

interface Props {
  readonly side: Side;
  readonly category: Category;
  readonly widgets: readonly WidgetInfo[];
  readonly zones: readonly string[];
  readonly modes: readonly Mode[];
  readonly t: Translate;
  readonly onChange: (id: string, patch: Override | null) => void;
}

const INHERIT = '';
const control = 'min-h-[2rem] rounded border border-slate-700 bg-slate-950 px-1 text-xs text-slate-100 focus-visible:ring-2 focus-visible:ring-cyan-400/40';

export const WidgetOverrides: React.FC<Props> = ({ side, category, widgets, zones, modes, t, onChange }) => {
  const list = widgets.filter((w) => w.category === category);
  return (
    <div className="rounded-xl bg-slate-900/60 p-3">
      <h4 className="mb-2 text-xs font-semibold uppercase tracking-widest text-on-surface-variant">{t('overrides_title', { category: t(`cat_${category}`) })}</h4>
      {list.length === 0 && <p className="text-xs text-on-surface-variant">{t('overrides_empty')}</p>}
      <ul className="flex flex-col gap-1.5">
        {list.map((w) => {
          const o = side.over[w.id] ?? {};
          const set = (patch: Override) => onChange(w.id, { ...o, ...patch });
          const clear = (key: keyof Override) => {
            const rest: Record<string, unknown> = { ...o };
            delete rest[key];
            onChange(w.id, rest as Override);
          };
          return (
            <li key={w.id} className="flex flex-wrap items-center gap-2">
              <span className="min-w-[8rem] flex-1 truncate text-xs text-slate-100">{w.name}</span>
              <select
                aria-label={t('layout_mode')}
                value={o.m ?? INHERIT}
                onChange={(e) => (e.target.value ? set({ m: e.target.value as Mode }) : clear('m'))}
                className={control}
              >
                <option value={INHERIT}>{t('overrides_inherit')}</option>
                {modes.map((m) => (
                  <option key={m} value={m}>
                    {t(`mode_${m}`)}
                  </option>
                ))}
              </select>
              <select
                aria-label={t('layout_move_to')}
                value={o.z ?? INHERIT}
                onChange={(e) => (e.target.value ? set({ z: e.target.value }) : clear('z'))}
                className={control}
              >
                <option value={INHERIT}>{t('overrides_inherit')}</option>
                {zones.map((z) => (
                  <option key={z} value={z}>
                    {t(`zone_${z}`)}
                  </option>
                ))}
              </select>
              <label className="flex min-h-[2rem] items-center gap-1 text-xs text-slate-300">
                <input type="checkbox" checked={o.h === true} onChange={(e) => (e.target.checked ? set({ h: true }) : clear('h'))} />
                {t('overrides_hide')}
              </label>
            </li>
          );
        })}
      </ul>
    </div>
  );
};
