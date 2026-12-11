export type Dictionary = Record<string, string>;

export interface FragmentMerge {
  readonly dictionary: Dictionary;
  readonly conflicts: readonly string[];
}

const FRAGMENT_PATH = /\/src\/(.+)\/language\/([A-Za-z0-9_-]+)\/[A-Za-z0-9_-]+\.json$/;

export function fragmentTarget(path: string): { scope: string; lang: string } | null {
  const match = path.match(FRAGMENT_PATH);
  return match ? { scope: match[1], lang: match[2].toLowerCase() } : null;
}

export function unwrapDictionary(data: unknown): Dictionary {
  if (!data || typeof data !== 'object') return {};
  const inner = (data as { dictionary?: unknown }).dictionary;
  return (inner && typeof inner === 'object' ? inner : data) as Dictionary;
}

export function mergeFragments(base: Dictionary, fragments: readonly Dictionary[]): FragmentMerge {
  const dictionary: Dictionary = { ...base };
  const conflicts: string[] = [];
  for (const fragment of fragments) {
    for (const [key, value] of Object.entries(fragment)) {
      if (Object.prototype.hasOwnProperty.call(dictionary, key)) {
        conflicts.push(key);
        continue;
      }
      dictionary[key] = value;
    }
  }
  return { dictionary, conflicts };
}
