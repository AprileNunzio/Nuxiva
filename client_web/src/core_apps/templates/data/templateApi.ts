import { asRecord, asString, requestJson } from '../../../node_apps/shared/data/http';

export const CATEGORIES = ['safety', 'conversation', 'personal', 'home', 'work', 'media', 'info', 'system', 'ambient'] as const;
export const MODES = ['min', 'std', 'max'] as const;
export const DEVICES = ['desktop', 'mobile'] as const;

export type Category = (typeof CATEGORIES)[number];
export type Mode = (typeof MODES)[number];
export type Device = (typeof DEVICES)[number];

export const GRID_LIMITS: Readonly<Record<Device, { readonly c: readonly [number, number]; readonly r: readonly [number, number] }>> = {
  desktop: { c: [4, 12], r: [3, 8] },
  mobile: { c: [2, 4], r: [4, 10] },
};
export const MAX_AREAS = 9;
export const CORE = 'core';

export interface Area {
  readonly id: string;
  readonly x: number;
  readonly y: number;
  readonly w: number;
  readonly h: number;
}

type PresetDef = { readonly c: number; readonly r: number; readonly areas: readonly (readonly [string, number, number, number, number])[] };
export const PRESETS: Readonly<Record<Device, Readonly<Record<string, PresetDef>>>> = {
  desktop: {
    orbita: { c: 12, r: 8, areas: [['z1', 0, 0, 3, 8], ['z2', 9, 0, 3, 8], ['z3', 3, 0, 6, 2], ['z4', 3, 6, 6, 2], [CORE, 3, 2, 6, 4]] },
    griglia: { c: 12, r: 8, areas: [[CORE, 4, 0, 4, 2], ['z1', 0, 2, 4, 6], ['z2', 4, 2, 4, 6], ['z3', 8, 2, 4, 6]] },
    laterali: { c: 12, r: 8, areas: [['z1', 0, 0, 3, 8], ['z2', 9, 0, 3, 8], [CORE, 3, 0, 6, 6], ['z3', 3, 6, 6, 2]] },
    pannello: { c: 12, r: 8, areas: [[CORE, 0, 0, 5, 8], ['z1', 5, 0, 7, 4], ['z2', 5, 4, 7, 4]] },
  },
  mobile: {
    pila: { c: 4, r: 10, areas: [[CORE, 0, 0, 4, 3], ['z1', 0, 3, 4, 5], ['z2', 0, 8, 4, 2]] },
    duo: { c: 4, r: 10, areas: [[CORE, 0, 0, 4, 3], ['z1', 0, 3, 2, 7], ['z2', 2, 3, 2, 7]] },
    striscia: { c: 4, r: 10, areas: [[CORE, 0, 0, 4, 2], ['z1', 0, 2, 4, 2], ['z2', 0, 4, 4, 6]] },
  },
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
  readonly grid: { readonly c: number; readonly r: number };
  readonly areas: readonly Area[];
  readonly zones: Readonly<Record<string, readonly Entry[]>>;
  readonly over: Readonly<Record<string, Override>>;
}

export interface Layout {
  readonly v: 2;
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

const DEFAULT_CONTENT: Readonly<Record<Device, Readonly<Record<string, readonly Entry[]>>>> = {
  desktop: {
    z1: [e('home'), e('personal')],
    z2: [e('info'), e('media'), e('work')],
    z3: [e('safety'), e('conversation')],
    z4: [e('system', 'min'), e('ambient', 'min')],
  },
  mobile: {
    z1: [e('safety'), e('home'), e('personal'), e('work'), e('info'), e('media'), e('conversation')],
    z2: [e('system', 'min'), e('ambient', 'min')],
  },
};

export function presetSide(device: Device, name?: string): Side {
  const presets = PRESETS[device];
  const def = presets[name && name in presets ? name : Object.keys(presets)[0]];
  const areas = def.areas.map(([id, x, y, w, h]) => ({ id, x, y, w, h }));
  const zones = Object.fromEntries(areas.filter((a) => a.id !== CORE).map((a) => [a.id, [...(DEFAULT_CONTENT[device][a.id] ?? [])]]));
  return { grid: { c: def.c, r: def.r }, areas, zones, over: {} };
}

export function defaultLayout(): Layout {
  return { v: 2, desktop: presetSide('desktop'), mobile: presetSide('mobile') };
}

const intIn = (v: unknown, min: number, max: number): number | null => (typeof v === 'number' && Number.isInteger(v) && v >= min && v <= max ? v : null);

export function overlaps(a: Omit<Area, 'id'>, b: Omit<Area, 'id'>): boolean {
  return a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
}

function parseAreas(value: unknown, c: number, r: number): Area[] | null {
  const list = Array.isArray(value) ? (value as unknown[]).slice(0, MAX_AREAS) : [];
  const out: Area[] = [];
  for (const item of list) {
    const o = asRecord(item);
    const id = typeof o.id === 'string' && /^(core|z[1-8])$/.test(o.id) ? o.id : null;
    const x = intIn(o.x, 0, c - 1);
    const y = intIn(o.y, 0, r - 1);
    const w = intIn(o.w, 1, c);
    const h = intIn(o.h, 1, r);
    if (id === null || x === null || y === null || w === null || h === null || x + w > c || y + h > r) continue;
    const area = { id, x, y, w, h };
    if (out.some((a) => a.id === id || overlaps(a, area))) continue;
    out.push(area);
  }
  return out.some((a) => a.id === CORE) && out.length > 1 ? out : null;
}

function parseSide(device: Device, value: unknown): Side {
  const raw = asRecord(value);
  const grid = asRecord(raw.grid);
  const limits = GRID_LIMITS[device];
  const c = intIn(grid.c, limits.c[0], limits.c[1]);
  const r = intIn(grid.r, limits.r[0], limits.r[1]);
  const areas = c !== null && r !== null ? parseAreas(raw.areas, c, r) : null;
  if (c === null || r === null || areas === null) return presetSide(device);
  const src = asRecord(raw.zones);
  const seen = new Set<string>();
  const zones: Record<string, Entry[]> = {};
  for (const area of areas.filter((a) => a.id !== CORE)) {
    const list = Array.isArray(src[area.id]) ? (src[area.id] as unknown[]) : [];
    zones[area.id] = list.flatMap((item) => {
      const o = asRecord(item);
      if (!isCategory(o.c) || seen.has(o.c)) return [];
      seen.add(o.c);
      return [{ c: o.c, m: isMode(o.m) ? o.m : 'std' }];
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
    if (typeof o.z === 'string' && o.z in zones) next.z = o.z;
    if (Object.keys(next).length) over[id] = next;
  }
  return { grid: { c, r }, areas, zones, over };
}

export function parseLayout(value: unknown): Layout {
  const raw = asRecord(value);
  return { v: 2, desktop: parseSide('desktop', raw.desktop), mobile: parseSide('mobile', raw.mobile) };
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

function rebuild(side: Side, areas: readonly Area[]): Side {
  const ids = new Set(areas.map((a) => a.id));
  const zones: Record<string, readonly Entry[]> = {};
  for (const a of areas) if (a.id !== CORE) zones[a.id] = side.zones[a.id] ?? [];
  const over: Record<string, Override> = {};
  for (const [k, v] of Object.entries(side.over)) {
    const { z, ...rest } = v;
    over[k] = z && ids.has(z) ? v : rest;
  }
  return { ...side, areas, zones, over };
}

export function applyPreset(device: Device, side: Side, name: string): Side {
  const next = presetSide(device, name);
  const flat = Object.values(side.zones).flat();
  const ids = Object.keys(next.zones);
  const zones: Record<string, Entry[]> = Object.fromEntries(ids.map((z) => [z, [] as Entry[]]));
  flat.forEach((item, i) => zones[ids[i % ids.length]].push(item));
  return rebuild({ ...next, zones, over: side.over }, next.areas);
}

export function resizeGrid(device: Device, side: Side, c: number, r: number): Side {
  const limits = GRID_LIMITS[device];
  const cols = Math.min(limits.c[1], Math.max(limits.c[0], c));
  const rows = Math.min(limits.r[1], Math.max(limits.r[0], r));
  const areas = side.areas.filter((a) => a.x + a.w <= cols && a.y + a.h <= rows);
  if (!areas.some((a) => a.id === CORE)) return side;
  return rebuild({ ...side, grid: { c: cols, r: rows } }, areas);
}

export function fits(side: Side, rect: Omit<Area, 'id'>, ignore?: string): boolean {
  return rect.w >= 1 && rect.h >= 1 && rect.x >= 0 && rect.y >= 0 && rect.x + rect.w <= side.grid.c && rect.y + rect.h <= side.grid.r && !side.areas.some((a) => a.id !== ignore && overlaps(a, rect));
}

export function addZone(side: Side, rect: Omit<Area, 'id'>): { readonly side: Side; readonly id: string } | null {
  const id = ['z1', 'z2', 'z3', 'z4', 'z5', 'z6', 'z7', 'z8'].find((z) => !side.areas.some((a) => a.id === z));
  if (!id || side.areas.length >= MAX_AREAS || !fits(side, rect)) return null;
  return { side: rebuild(side, [...side.areas, { id, ...rect }]), id };
}

export function updateArea(side: Side, id: string, rect: Omit<Area, 'id'>): Side {
  if (!fits(side, rect, id)) return side;
  return rebuild(side, side.areas.map((a) => (a.id === id ? { id, ...rect } : a)));
}

export function removeZone(side: Side, id: string): Side {
  return id === CORE ? side : rebuild(side, side.areas.filter((a) => a.id !== id));
}

export function makeCore(side: Side, id: string): Side {
  const old = side.areas.find((a) => a.id === CORE);
  const target = side.areas.find((a) => a.id === id);
  if (!old || !target || id === CORE) return side;
  const areas = side.areas.map((a) => (a.id === id ? { ...a, id: CORE } : a.id === CORE ? { ...a, id } : a));
  return rebuild({ ...side, zones: { ...side.zones, [id]: [] } }, areas);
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
