import { describe, expect, it } from 'vitest';
import { baseOf, dictionaryFor, directionOf, resolveLanguage } from './resolveLanguage';

const available = ['en', 'es', 'fr', 'it', 'pt'];

describe('resolveLanguage', () => {
  it('prefers the first candidate that is supported', () => {
    expect(resolveLanguage(['de', 'fr-CA', 'es'], available)).toBe('fr');
  });

  it('falls back to a regional base then to English', () => {
    expect(resolveLanguage(['pt-BR'], available)).toBe('pt');
    expect(resolveLanguage(['ja', 'ar'], available)).toBe('en');
    expect(resolveLanguage([], available)).toBe('en');
    expect(resolveLanguage([null, undefined, ''], available)).toBe('en');
  });

  it('uses the first available language when English is missing', () => {
    expect(resolveLanguage(['ja'], ['it', 'fr'])).toBe('it');
  });

  it('keeps an exact regional tag when it is available', () => {
    expect(resolveLanguage(['pt_BR'], ['en', 'pt-br', 'pt'])).toBe('pt-br');
  });
});

describe('directionOf', () => {
  it('detects right-to-left scripts', () => {
    for (const tag of ['ar', 'ar-EG', 'he', 'fa', 'ur', 'ckb']) expect(directionOf(tag)).toBe('rtl');
    for (const tag of ['en', 'ja', 'hi', 'zh-Hans', 'sw']) expect(directionOf(tag)).toBe('ltr');
  });
});

describe('dictionaryFor', () => {
  const dictionaries = { en: 'EN', it: 'IT', pt: 'PT' };

  it('walks exact, base, then English', () => {
    expect(dictionaryFor(dictionaries, 'pt-BR')).toBe('PT');
    expect(dictionaryFor(dictionaries, 'ja')).toBe('EN');
    expect(dictionaryFor({ it: 'IT' }, 'ja')).toBeUndefined();
  });

  it('extracts the base of malformed tags safely', () => {
    expect(baseOf('')).toBe('');
    expect(baseOf('EN_us')).toBe('en');
  });
});
