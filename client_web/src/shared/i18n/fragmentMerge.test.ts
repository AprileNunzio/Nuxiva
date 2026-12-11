import { readdirSync, readFileSync, statSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { describe, expect, it } from 'vitest';
import { fragmentTarget, mergeFragments, unwrapDictionary } from './fragmentMerge';

const SRC = resolve(__dirname, '../..');

function languageDirs(dir: string, found: string[] = []): string[] {
  for (const name of readdirSync(dir)) {
    const path = join(dir, name);
    if (!statSync(path).isDirectory()) continue;
    if (name === 'language') found.push(path);
    else languageDirs(path, found);
  }
  return found;
}

function read(path: string) {
  return unwrapDictionary(JSON.parse(readFileSync(path, 'utf8')));
}

describe('language fragments', () => {
  it('parses fragment paths into scope and language', () => {
    expect(fragmentTarget('/src/core_apps/people/language/en/vitals.json')).toEqual({ scope: 'core_apps/people', lang: 'en' });
    expect(fragmentTarget('/src/core_apps/people/language/en.json')).toBeNull();
  });

  it('merges fragments and reports clashes instead of overwriting', () => {
    const merged = mergeFragments({ a: '1' }, [{ b: '2' }, { a: '3' }]);
    expect(merged.dictionary).toEqual({ a: '1', b: '2' });
    expect(merged.conflicts).toEqual(['a']);
  });

  it('keeps every shipped fragment beside its base file without clashes', () => {
    for (const dir of languageDirs(SRC)) {
      for (const lang of readdirSync(dir).filter((name) => statSync(join(dir, name)).isDirectory())) {
        const base = read(join(dir, `${lang}.json`));
        const parts = readdirSync(join(dir, lang)).filter((name) => name.endsWith('.json')).sort();
        const merged = mergeFragments(base, parts.map((name) => read(join(dir, lang, name))));
        expect(merged.conflicts, `${dir}/${lang}`).toEqual([]);
      }
    }
  });

  it('gives every language of a scope the same keys', () => {
    for (const dir of languageDirs(SRC)) {
      const langs = readdirSync(dir).filter((name) => statSync(join(dir, name)).isDirectory());
      const shapes = langs.map((lang) => readdirSync(join(dir, lang)).sort().join(','));
      expect(new Set(shapes).size, dir).toBeLessThanOrEqual(1);
    }
  });
});
