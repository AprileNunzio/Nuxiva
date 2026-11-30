const RIGHT_TO_LEFT: ReadonlySet<string> = new Set(['ar', 'he', 'fa', 'ur', 'ps', 'sd', 'yi', 'dv', 'ug', 'ckb']);
const BASE = 'en';

export function baseOf(tag: string): string {
  return String(tag ?? '').trim().toLowerCase().split(/[-_]/)[0] ?? '';
}

export function resolveLanguage(candidates: readonly (string | null | undefined)[], available: readonly string[]): string {
  const known = new Set(available.map(code => code.toLowerCase()));
  for (const candidate of candidates) {
    const tag = String(candidate ?? '').trim().toLowerCase().replace('_', '-');
    if (!tag) continue;
    if (known.has(tag)) return tag;
    const base = baseOf(tag);
    if (known.has(base)) return base;
  }
  if (known.has(BASE)) return BASE;
  return available[0] ?? BASE;
}

export function directionOf(tag: string): 'rtl' | 'ltr' {
  return RIGHT_TO_LEFT.has(baseOf(tag)) ? 'rtl' : 'ltr';
}

export function dictionaryFor<T>(dictionaries: Readonly<Record<string, T>>, tag: string): T | undefined {
  return dictionaries[tag.toLowerCase()] ?? dictionaries[baseOf(tag)] ?? dictionaries[BASE];
}
