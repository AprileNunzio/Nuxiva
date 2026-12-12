export function stabilize<T>(previous: T | null | undefined, next: T): T {
  if (previous === next || previous === null || previous === undefined) {
    return next;
  }
  if (Array.isArray(previous) && Array.isArray(next)) {
    const merged = next.map((item, index) => (index < previous.length ? stabilize(previous[index], item) : item));
    const same = merged.length === previous.length && merged.every((item, index) => item === previous[index]);
    return (same ? previous : merged) as T;
  }
  if (isRecord(previous) && isRecord(next)) {
    const keys = Object.keys(next);
    const merged: Record<string, unknown> = {};
    let same = keys.length === Object.keys(previous).length;
    for (const key of keys) {
      const value = key in previous ? stabilize(previous[key], next[key]) : next[key];
      merged[key] = value;
      if (value !== previous[key] || !(key in previous)) {
        same = false;
      }
    }
    return (same ? previous : merged) as T;
  }
  return Object.is(previous, next) ? previous : next;
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return typeof value === 'object' && value !== null && !Array.isArray(value);
}
