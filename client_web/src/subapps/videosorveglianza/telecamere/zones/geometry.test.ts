import { describe, expect, it } from 'vitest';
import { pointer, polygonToRect, rectFromPoints, rectToPolygon } from './geometry';

describe('zone geometry', () => {
  it('orders corners and clamps to the image', () => {
    expect(rectFromPoints(0.6, 0.8, 0.2, 0.1)).toEqual([0.2, 0.1, 0.4, 0.7]);
    expect(rectFromPoints(-1, -1, 2, 2)).toEqual([0, 0, 1, 1]);
  });

  it('rejects tiny drags', () => {
    expect(rectFromPoints(0.5, 0.5, 0.51, 0.9)).toBeNull();
  });

  it('round-trips rectangle and polygon', () => {
    const rect = [0.1, 0.2, 0.3, 0.4] as const;
    expect(polygonToRect(rectToPolygon(rect))).toEqual(rect);
    expect(polygonToRect([])).toBeNull();
  });

  it('normalises pointer positions and survives an empty box', () => {
    const box = { left: 10, top: 20, width: 200, height: 100 } as DOMRect;
    expect(pointer(110, 70, box)).toEqual([0.5, 0.5]);
    expect(pointer(0, 0, box)).toEqual([0, 0]);
    expect(pointer(5, 5, { ...box, width: 0 } as DOMRect)).toEqual([0, 0]);
  });
});
