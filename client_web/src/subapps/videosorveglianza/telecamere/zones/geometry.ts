import type { Rect } from './types';

export const MIN_SIDE = 0.02;
export const MAX_MASKS = 16;

const clamp = (value: number): number => Math.min(1, Math.max(0, value));

export function rectFromPoints(ax: number, ay: number, bx: number, by: number): Rect | null {
  const x0 = clamp(Math.min(ax, bx));
  const y0 = clamp(Math.min(ay, by));
  const x1 = clamp(Math.max(ax, bx));
  const y1 = clamp(Math.max(ay, by));
  const width = x1 - x0;
  const height = y1 - y0;
  if (width < MIN_SIDE || height < MIN_SIDE) {
    return null;
  }
  return [round(x0), round(y0), round(width), round(height)];
}

export function rectToPolygon(rect: Rect): readonly (readonly [number, number])[] {
  const [x, y, w, h] = rect;
  return [
    [x, y],
    [round(x + w), y],
    [round(x + w), round(y + h)],
    [x, round(y + h)],
  ];
}

export function polygonToRect(points: readonly (readonly [number, number])[]): Rect | null {
  if (points.length < 3) {
    return null;
  }
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  return rectFromPoints(Math.min(...xs), Math.min(...ys), Math.max(...xs), Math.max(...ys));
}

export function pointer(clientX: number, clientY: number, box: DOMRect): readonly [number, number] {
  if (box.width <= 0 || box.height <= 0) {
    return [0, 0];
  }
  return [clamp((clientX - box.left) / box.width), clamp((clientY - box.top) / box.height)];
}

function round(value: number): number {
  return Math.round(value * 1000) / 1000;
}
