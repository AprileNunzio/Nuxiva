export const compact = (value: number, locale: string): string => new Intl.NumberFormat(locale, { notation: 'compact', maximumFractionDigits: 1 }).format(value);

export const percent = (part: number, whole: number): number => (whole > 0 ? Math.min(100, Math.round((part / whole) * 100)) : 0);

export const lines = (value: string): string[] =>
  value
    .split(/[\n,]+/)
    .map((item) => item.trim())
    .filter(Boolean);

export const presetKey = (id: string): string => `dns_preset_${id.replace(/-/g, '_')}`;

export const ACTION_TONE: Record<string, 'emerald' | 'cyan' | 'rose' | 'amber' | 'slate'> = {
  allowed: 'emerald',
  cached: 'cyan',
  blocked: 'rose',
  cname: 'rose',
  rebinding: 'amber',
  failed: 'amber',
  limited: 'amber',
  dropped: 'slate',
};

export const actionKind = (action: string): string => action.split(':')[0] ?? action;
