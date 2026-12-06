import { asRecord, asString, requestJson } from '../../../node_apps/shared/data/http';

export const CATEGORIES = ['safety', 'conversation', 'personal', 'home', 'work', 'media', 'info', 'system', 'ambient'] as const;
export const MODES = ['min', 'std', 'max'] as const;
export const DEVICES = ['desktop', 'mobile'] as const;

export type Category = (typeof CATEGORIES)[number];
export type Mode = (typeof MODES)[number];
export type Device = (typeof DEVICES)[number];

export const PRESETS: Readonly<Record<Device, Readonly<Record<string, readonly string[]>>>> = {
  desktop: { orbita: ['left', 'right', 'top', 'bottom'], griglia: ['c1', 'c2', 'c3'], laterali: ['left', 'right', 'bottom'], pannello: ['r1', 'r2'] },
  mobile: { pila: ['a', 'b'], duo: ['a', 'b'], striscia: ['a', 'b'] },
};

export const PREVIEW: Readonly<Record<string, Readonly<Record<string, string>>>> = {
  orbita: { left: '1 / 1 / 4 / 2', top: '1 / 2 / 2 / 3', right: '1 / 3 / 4 / 4', bottom: '3 / 2 / 4 / 3' },
  griglia: { c1: '2 / 1 / 3 / 2', c2: '2 / 2 / 3 / 3', c3: '2 / 3 / 3 / 4' },
  laterali: { left: '1 / 1 / 3 / 2', right: '1 / 3 / 3 / 4', bottom: '2 / 2 / 3 / 3' },
  pannello: { r1: '1 / 2 / 2 / 3', r2: '2 / 2 / 3 / 3' },
  pila: { a: '2 / 1 / 3 / 2', b: '3 / 1 / 4 / 2' },
  duo: { a: '2 / 1 / 4 / 2', b: '2 / 2 / 4 / 3' },
  striscia: { a: '2 / 1 / 3 / 2', b: '3 / 1 / 4 / 2' },
};

export interface Entry {
  readonly c: Category;
  readonly m: Mode;
}

export interface Override {
  readonly m?: Mode;
  readonly h?: true;
  readonly z?: string;
}

export interface Side {
  readonly preset: string;
  readonly zones: Readonly<Record<string, readonly Entry[]>>;
  readonly over: Readonly<Record<string, Override>>;
}

export interface Layout {
  readonly v: 1;
  readonly desktop: Side;
  readonly mobile: Side;
}

export interface WidgetInfo {
  readonly id: string;
  readonly name: string;
  readonly category: Category | null;
}

export interface CustomTemplate {
  readonly id: string;
  readonly name: string;
  readonly layout: Layout;
}

export interface TemplateLibrary {
  readonly builtin: readonly string[];
  readonly default: string;
  readonly custom: readonly CustomTemplate[];
}

const WIDGET_ID = /^[a-z0-9_]{1,48}$/;
const isCategory = (v: unknown): v is Category => typeof v === 'string' && (CATEGORIES as readonly string[]).includes(v);
const isMode = (v: unknown): v is Mode => typeof v === 'string' && (MODES as readonly string[]).includes(v);
const e = (c: Category, m: Mode = 'std'): Entry => ({ c, m });

export function defaultLayout(): Layout {
  return {
    v: 1,
    desktop: {
      preset: 'orbita',
      zones: { left: [e('home'), e('personal')], right: [e('info'), e('media'), e('work')], top: [e('safety'), e('conversation')], bottom: [e('system', 'min'), e('ambient', 'min')] },
      over: {},
    },
    mobile: {
      preset: 'pila',
      zones: { a: [e('safety'), e('home'), e('personal'), e('work'), e('info'), e('media'), e('conversation')], b: [e('system', 'min'), e('ambient', 'min')] },
      over: {},
    },
  };
}

function parseSide(device: Device, value: unknown): Side {
  const raw = asRecord(value);
  const names = Object.keys(PRESETS[device]);
  const preset = typeof raw.preset === 'string' && names.includes(raw.preset) ? raw.preset : names[0];
  const ids = PRESETS[device][preset];
  const src = asRecord(raw.zones);
  const seen = new Set<string>();
  const zones: Record<string, Entry[]> = {};
  for (const zone of ids) {
    const list = Array.isArray(src[zone]) ? (src[zone] as unknown[]) : [];
    zones[zone] = list.flatMap((item) => {
      const r = asRecord(item);
      if (!isCategory(r.c) || seen.has(r.c)) return [];
      seen.add(r.c);
      return [{ c: r.c, m: isMode(r.m) ? r.m : 'std' }];
    });
  }
  const over: Record<string, Override> = {};
  const srcOver = asRecord(raw.over);
  for (const id of Object.keys(srcOver).slice(0, 400)) {
    const o = asRecord(srcOver[id]);
    if (!WIDGET_ID.test(id)) continue;
    const next: { m?: Mode; h?: true; z?: string } = {};
    if (isMode(o.m)) next.m = o.m;
    if (o.h === true) next.h = true;
    if (typeof o.z === 'string' && ids.includes(o.z)) next.z = o.z;
    if (Object.keys(next).length) over[id] = next;
  }
  return { preset, zones, over };
}

export function parseLayout(value: unknown): Layout {
  const raw = asRecord(value);
  return { v: 1, desktop: parseSide('desktop', raw.desktop), mobile: parseSide('mobile', raw.mobile) };
}

function parseLibrary(value: unknown): TemplateLibrary {
  const data = asRecord(value);
  const builtin = Array.isArray(data.builtin) ? data.builtin.filter((t): t is string => typeof t === 'string') : [];
  const list = Array.isArray(data.custom) ? (data.custom as unknown[]) : [];
  const custom = list.flatMap((item) => {
    const r = asRecord(item);
    const id = asString(r.id, 32);
    return id ? [{ id, name: asString(r.name, 40) ?? id, layout: parseLayout(r.layout) }] : [];
  });
  return { builtin, default: asString(data.default, 32) ?? '', custom };
}

export async function fetchLibrary(signal?: AbortSignal): Promise<TemplateLibrary> {
  return parseLibrary(await requestJson<unknown>('/api/display-templates', { signal }));
}

export async function saveTemplate(id: string, name: string, layout: Layout): Promise<TemplateLibrary> {
  return parseLibrary(await requestJson<unknown>(`/api/display-templates/${encodeURIComponent(id)}`, { method: 'PUT', body: JSON.stringify({ name, layout }) }));
}

export async function deleteTemplate(id: string): Promise<TemplateLibrary> {
  return parseLibrary(await requestJson<unknown>(`/api/display-templates/${encodeURIComponent(id)}`, { method: 'DELETE' }));
}

export const SLUG = /^[a-z0-9_]{2,32}$/;

export function slugify(name: string): string {
  const base = name.toLowerCase().normalize('NFD').replace(/[\u0300-\u036f]/g, '').replace(/[^a-z0-9]+/g, '_').replace(/^_+|_+$/g, '').slice(0, 32);
  return base.length >= 2 ? base : `tpl_${Date.now().toString(36)}`.slice(0, 32);
}

export async function fetchWidgets(signal?: AbortSignal): Promise<readonly WidgetInfo[]> {
  const data = asRecord(await requestJson<unknown>('/api/widgets', { signal }));
  const list = Array.isArray(data.widgets) ? (data.widgets as unknown[]) : [];
  return list.flatMap((item) => {
    const w = asRecord(item);
    const id = asString(w.id, 48);
    if (!id || !WIDGET_ID.test(id)) return [];
    return [{ id, name: asString(w.name, 60) ?? id, category: isCategory(w.category) ? w.category : null }];
  });
}

export function zoneOf(side: Side, category: Category): string {
  return Object.keys(side.zones).find((z) => side.zones[z].some((i) => i.c === category)) ?? '';
}

export function switchPreset(device: Device, side: Side, preset: string): Side {
  const ids = PRESETS[device][preset];
  const flat = Object.values(side.zones).flat();
  const zones: Record<string, Entry[]> = Object.fromEntries(ids.map((z) => [z, [] as Entry[]]));
  flat.forEach((item, i) => zones[ids[i % ids.length]].push(item));
  const over: Record<string, Override> = {};
  for (const [id, o] of Object.entries(side.over)) {
    const next: { m?: Mode; h?: true } = {};
    if (o.m) next.m = o.m;
    if (o.h) next.h = true;
    if (Object.keys(next).length) over[id] = next;
  }
  return { preset, zones, over };
}

export function moveCategory(side: Side, category: Category, zone: string | null, index?: number): Side {
  const zones: Record<string, Entry[]> = {};
  let moved: Entry = { c: category, m: 'std' };
  for (const z of Object.keys(side.zones)) {
    zones[z] = side.zones[z].filter((i) => {
      if (i.c === category) moved = i;
      return i.c !== category;
    });
  }
  if (zone && zones[zone]) zones[zone].splice(Math.min(index ?? zones[zone].length, zones[zone].length), 0, moved);
  return { ...side, zones };
}

export function setMode(side: Side, category: Category, mode: Mode): Side {
  const zones = Object.fromEntries(Object.entries(side.zones).map(([z, list]) => [z, list.map((i) => (i.c === category ? { ...i, m: mode } : i))]));
  return { ...side, zones };
}

export function setOverride(side: Side, id: string, patch: Override | null): Side {
  const over = { ...side.over };
  if (patch && Object.keys(patch).length) over[id] = patch;
  else delete over[id];
  return { ...side, over };
}
