import { describe, expect, it } from 'vitest';
import { markDismissed, shouldOffer, wasDismissed } from './dismissal';

function memory(initial: Record<string, string> = {}) {
  const data = { ...initial };
  return {
    data,
    getItem: (key: string) => data[key] ?? null,
    setItem: (key: string, value: string) => {
      data[key] = value;
    },
  };
}

describe('profile chooser dismissal', () => {
  it('is not dismissed until marked', () => {
    const storage = memory();
    expect(wasDismissed(storage)).toBe(false);
    markDismissed(storage);
    expect(wasDismissed(storage)).toBe(true);
  });

  it('survives a storage that throws', () => {
    const broken = {
      getItem: () => {
        throw new Error('blocked');
      },
      setItem: () => {
        throw new Error('blocked');
      },
    };
    expect(wasDismissed(broken)).toBe(false);
    expect(() => markDismissed(broken)).not.toThrow();
  });

  it('offers the popup only when nothing was chosen or dismissed', () => {
    expect(shouldOffer(false, false)).toBe(true);
    expect(shouldOffer(true, false)).toBe(false);
    expect(shouldOffer(false, true)).toBe(false);
  });
});
