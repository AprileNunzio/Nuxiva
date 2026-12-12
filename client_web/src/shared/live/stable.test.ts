import { describe, expect, it } from 'vitest';
import { MAX_FLASH_HZ, safeFrameInterval } from './frameRate';
import { stabilize } from './stable';

describe('stabilize', () => {
  it('keeps the previous reference when data is deeply equal', () => {
    const previous = { a: 1, list: [{ id: 'x', v: 2 }], nested: { on: true } };
    const next = { a: 1, list: [{ id: 'x', v: 2 }], nested: { on: true } };
    expect(stabilize(previous, next)).toBe(previous);
  });

  it('reuses untouched branches when only one value changes', () => {
    const previous = { a: { n: 1 }, b: { n: 2 } };
    const next = { a: { n: 1 }, b: { n: 3 } };
    const result = stabilize(previous, next);
    expect(result).not.toBe(previous);
    expect(result.a).toBe(previous.a);
    expect(result.b).toEqual({ n: 3 });
  });

  it('detects added and removed keys and array length changes', () => {
    expect(stabilize({ a: 1 } as Record<string, number>, { a: 1, b: 2 })).toEqual({ a: 1, b: 2 });
    expect(stabilize({ a: 1, b: 2 } as Record<string, number>, { a: 1 })).toEqual({ a: 1 });
    const previous = [1, 2, 3];
    expect(stabilize(previous, [1, 2])).toEqual([1, 2]);
    expect(stabilize(previous, [1, 2, 3, 4])).toEqual([1, 2, 3, 4]);
  });

  it('accepts the first value and primitive changes', () => {
    expect(stabilize(null, { a: 1 })).toEqual({ a: 1 });
    expect(stabilize(1, 2)).toBe(2);
  });
});

describe('safeFrameInterval', () => {
  it('never allows more than 3 updates per second', () => {
    expect(1000 / safeFrameInterval(10)).toBeLessThan(MAX_FLASH_HZ);
    expect(safeFrameInterval(5000)).toBe(5000);
    expect(1000 / safeFrameInterval(Number.NaN)).toBeLessThan(MAX_FLASH_HZ);
  });
});
