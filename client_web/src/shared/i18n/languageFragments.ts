/// <reference types="vite/client" />
import { reportError } from '../errors/errorBus';
import { Dictionary, fragmentTarget, mergeFragments, unwrapDictionary } from './fragmentMerge';

const fragmentModules = import.meta.glob('/src/**/language/*/*.json', { eager: true, import: 'default' }) as Record<string, unknown>;

const fragmentsByScope = new Map<string, Dictionary[]>();

for (const path of Object.keys(fragmentModules).sort()) {
  const target = fragmentTarget(path);
  if (!target) continue;
  const key = `${target.scope}\u0000${target.lang}`;
  const list = fragmentsByScope.get(key) ?? [];
  list.push(unwrapDictionary(fragmentModules[path]));
  fragmentsByScope.set(key, list);
}

export function withFragments(scope: string, lang: string, base: Dictionary): Dictionary {
  const fragments = fragmentsByScope.get(`${scope}\u0000${lang}`);
  if (!fragments) return base;
  const { dictionary, conflicts } = mergeFragments(base, fragments);
  if (conflicts.length > 0) {
    reportError('i18n_fragment_conflict', new Error(`${scope}/${lang}: ${conflicts.join(',')}`));
  }
  return dictionary;
}
