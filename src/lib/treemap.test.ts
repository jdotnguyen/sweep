import { describe, expect, it } from 'vitest';
import { foldSmall, squarify } from './treemap';

describe('squarify', () => {
  const bounds = { x: 0, y: 0, w: 600, h: 400 };

  it('fills the bounds with areas proportional to size', () => {
    const items = [6, 6, 4, 3, 2, 2, 1];
    const placed = squarify(items, (n) => n, bounds);
    expect(placed).toHaveLength(items.length);
    const total = placed.reduce((s, p) => s + p.w * p.h, 0);
    expect(total).toBeCloseTo(600 * 400, 3);
    const unit = (600 * 400) / 24;
    for (const p of placed) expect(p.w * p.h).toBeCloseTo(p.item * unit, 3);
  });

  it('keeps every rectangle inside the bounds', () => {
    const placed = squarify([50, 20, 10, 5, 5, 3, 1, 1], (n) => n, bounds);
    for (const p of placed) {
      expect(p.x).toBeGreaterThanOrEqual(-1e-9);
      expect(p.y).toBeGreaterThanOrEqual(-1e-9);
      expect(p.x + p.w).toBeLessThanOrEqual(600 + 1e-6);
      expect(p.y + p.h).toBeLessThanOrEqual(400 + 1e-6);
    }
  });

  it('produces reasonable aspect ratios', () => {
    const placed = squarify([10, 9, 8, 7, 6, 5, 4, 3, 2, 1], (n) => n, bounds);
    const worst = Math.max(...placed.map((p) => Math.max(p.w / p.h, p.h / p.w)));
    expect(worst).toBeLessThan(4);
  });

  it('handles empty input and zero sizes', () => {
    expect(squarify([], (n: number) => n, bounds)).toEqual([]);
    expect(squarify([0, 0], (n) => n, bounds)).toEqual([]);
  });
});

describe('foldSmall', () => {
  it('folds slivers into other', () => {
    const { shown, other } = foldSmall([100, 50, 1, 1, 1], (n) => n, 10, 0.01);
    expect(shown).toEqual([100, 50]);
    expect(other).toBe(3);
  });
});
