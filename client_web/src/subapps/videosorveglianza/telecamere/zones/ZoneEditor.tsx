import { useCallback, useEffect, useRef, useState } from 'react';
import { Eraser, Save } from 'lucide-react';
import { useScopedI18n } from '../../../../shared/i18n/useScopedI18n';
import { Snapshot } from '../components/Snapshot';
import { loadZones, saveZones } from './api';
import { MAX_MASKS, pointer, polygonToRect, rectFromPoints, rectToPolygon } from './geometry';
import { TARGETS, type Rect, type ZoneOptions, type ZoneTarget } from './types';

interface Props {
  readonly sourceId: string;
  readonly name: string;
}

const EMPTY: ZoneOptions = { visitor_zone: [], gate_zone: [], privacy_masks: [], auto_widget: true };

const TONE: Record<ZoneTarget, string> = {
  visitor_zone: 'rgba(56,189,248,0.35)',
  gate_zone: 'rgba(250,204,21,0.35)',
  privacy_masks: 'rgba(0,0,0,0.75)',
};

function rectsOf(options: ZoneOptions, target: ZoneTarget): readonly Rect[] {
  if (target === 'privacy_masks') {
    return options.privacy_masks;
  }
  const rect = polygonToRect(options[target]);
  return rect ? [rect] : [];
}

function withRects(options: ZoneOptions, target: ZoneTarget, rects: readonly Rect[]): ZoneOptions {
  if (target === 'privacy_masks') {
    return { ...options, privacy_masks: rects.slice(0, MAX_MASKS) };
  }
  const first = rects[0];
  return { ...options, [target]: first ? rectToPolygon(first) : [] };
}

export function ZoneEditor({ sourceId, name }: Props) {
  const { t } = useScopedI18n('subapps/videosorveglianza/telecamere/zones');
  const [options, setOptions] = useState<ZoneOptions>(EMPTY);
  const [target, setTarget] = useState<ZoneTarget>('visitor_zone');
  const [draft, setDraft] = useState<Rect | null>(null);
  const [error, setError] = useState('');
  const [saved, setSaved] = useState(false);
  const [busy, setBusy] = useState(false);
  const surface = useRef<HTMLDivElement | null>(null);
  const origin = useRef<readonly [number, number] | null>(null);

  useEffect(() => {
    let alive = true;
    void loadZones(sourceId).then((res) => {
      if (!alive) {
        return;
      }
      if (res.ok && res.data) {
        setOptions({ ...EMPTY, ...res.data });
        setError('');
      } else {
        setError(res.code);
      }
    });
    return () => {
      alive = false;
    };
  }, [sourceId]);

  const point = useCallback((event: React.PointerEvent) => {
    const box = surface.current?.getBoundingClientRect();
    return box ? pointer(event.clientX, event.clientY, box) : ([0, 0] as const);
  }, []);

  const begin = (event: React.PointerEvent) => {
    event.currentTarget.setPointerCapture(event.pointerId);
    origin.current = point(event);
    setDraft(null);
    setSaved(false);
  };

  const move = (event: React.PointerEvent) => {
    const start = origin.current;
    if (start) {
      const [x, y] = point(event);
      setDraft(rectFromPoints(start[0], start[1], x, y));
    }
  };

  const finish = () => {
    origin.current = null;
    if (draft) {
      const current = rectsOf(options, target);
      setOptions(withRects(options, target, target === 'privacy_masks' ? [...current, draft] : [draft]));
    }
    setDraft(null);
  };

  const clear = () => {
    setOptions(withRects(options, target, []));
    setSaved(false);
  };

  const removeAt = (index: number) => {
    setOptions(withRects(options, target, rectsOf(options, target).filter((_, i) => i !== index)));
    setSaved(false);
  };

  const save = async () => {
    setBusy(true);
    const res = await saveZones(sourceId, {
      visitor_zone: options.visitor_zone,
      gate_zone: options.gate_zone,
      privacy_masks: options.privacy_masks,
      auto_widget: options.auto_widget,
    });
    setBusy(false);
    if (res.ok && res.data) {
      setOptions({ ...EMPTY, ...res.data });
      setError('');
      setSaved(true);
    } else {
      setError(res.code);
    }
  };

  const errorKey = `err_${error.replace(/[^a-z0-9]+/gi, '_')}`;
  const translated = t(errorKey);
  const message = translated === errorKey ? t('err_generic') : translated;

  const shown = TARGETS.flatMap((tg) => rectsOf(options, tg).map((rect) => ({ tg, rect })));
  const current = rectsOf(options, target);

  return (
    <section className="rounded-2xl border border-outline-variant/50 bg-surface-container p-4">
      <h3 className="mb-3 text-sm font-bold text-on-surface">{t('title', { name })}</h3>
      <div role="tablist" aria-label={t('targets')} className="mb-3 flex flex-wrap gap-2">
        {TARGETS.map((tg) => (
          <button
            key={tg}
            type="button"
            role="tab"
            aria-selected={tg === target}
            onClick={() => setTarget(tg)}
            className={`rounded-xl px-3 py-1.5 text-xs font-semibold transition-colors ${
              tg === target ? 'bg-primary text-on-primary' : 'bg-surface-container-high text-on-surface'
            }`}
          >
            {t(`target_${tg}`)}
          </button>
        ))}
      </div>
      <p className="mb-2 text-xs text-on-surface-variant">{t(`hint_${target}`)}</p>
      <div className="relative">
        <Snapshot sourceId={sourceId} name={name} offlineLabel={t('offline')} liveLabel={t('live')} />
        <div
          ref={surface}
          data-testid="zone-surface"
          className="absolute inset-0 cursor-crosshair touch-none"
          onPointerDown={begin}
          onPointerMove={move}
          onPointerUp={finish}
          onPointerCancel={finish}
        >
          {shown.map(({ tg, rect }, index) => (
            <div
              key={`${tg}-${index}`}
              className="absolute border border-white/70"
              style={{
                left: `${rect[0] * 100}%`,
                top: `${rect[1] * 100}%`,
                width: `${rect[2] * 100}%`,
                height: `${rect[3] * 100}%`,
                background: TONE[tg],
                outline: tg === target ? '2px solid rgba(255,255,255,0.9)' : 'none',
              }}
            />
          ))}
          {draft && (
            <div
              className="absolute border-2 border-dashed border-white"
              style={{
                left: `${draft[0] * 100}%`,
                top: `${draft[1] * 100}%`,
                width: `${draft[2] * 100}%`,
                height: `${draft[3] * 100}%`,
              }}
            />
          )}
        </div>
      </div>
      {current.length > 0 && target === 'privacy_masks' && (
        <ul className="mt-3 flex flex-wrap gap-2">
          {current.map((_, index) => (
            <li key={index}>
              <button
                type="button"
                onClick={() => removeAt(index)}
                className="rounded-lg bg-surface-container-high px-2.5 py-1 text-[11px] font-medium text-on-surface hover:bg-surface-container-highest"
              >
                {t('remove_mask', { n: String(index + 1) })}
              </button>
            </li>
          ))}
        </ul>
      )}
      <label className="mt-3 flex items-center gap-2 text-xs text-on-surface">
        <input
          type="checkbox"
          checked={options.auto_widget}
          onChange={(event) => {
            setOptions({ ...options, auto_widget: event.target.checked });
            setSaved(false);
          }}
        />
        {t('auto_widget')}
      </label>
      <div className="mt-3 flex flex-wrap items-center gap-2">
        <button
          type="button"
          onClick={clear}
          className="flex items-center gap-1.5 rounded-xl border border-outline-variant bg-surface-container-high px-3 py-2 text-xs font-semibold text-on-surface"
        >
          <Eraser className="h-3.5 w-3.5" />
          {t('clear')}
        </button>
        <button
          type="button"
          onClick={() => void save()}
          disabled={busy}
          className="flex items-center gap-1.5 rounded-xl bg-primary px-4 py-2 text-xs font-bold text-on-primary disabled:opacity-60"
        >
          <Save className="h-3.5 w-3.5" />
          {t('save')}
        </button>
        {saved && <span role="status" className="text-xs text-emerald-500">{t('saved')}</span>}
        {error && <span role="alert" className="text-xs text-error">{message}</span>}
      </div>
    </section>
  );
}
