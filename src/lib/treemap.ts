// Squarified treemap layout (Bruls, Huizing & van Wijk, 2000).

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

export interface Placed<T> extends Rect {
  item: T;
}

/** Lays out `items` (sizes must be > 0, largest first gives the best result) in `bounds`. */
export function squarify<T>(items: T[], size: (t: T) => number, bounds: Rect): Placed<T>[] {
  const total = items.reduce((s, t) => s + size(t), 0);
  if (total <= 0 || bounds.w <= 0 || bounds.h <= 0) return [];
  const scale = (bounds.w * bounds.h) / total;
  const queue = items.map((item) => ({ item, area: size(item) * scale })).filter((e) => e.area > 0);
  const out: Placed<T>[] = [];
  let rect = { ...bounds };

  while (queue.length) {
    const short = Math.min(rect.w, rect.h);
    const row: typeof queue = [];
    let rowArea = 0;
    // Grow the row while the worst aspect ratio improves.
    while (queue.length) {
      const next = queue[0];
      const withNext = worst([...row.map((r) => r.area), next.area], rowArea + next.area, short);
      const without = row.length ? worst(row.map((r) => r.area), rowArea, short) : Infinity;
      if (row.length && withNext > without) break;
      row.push(queue.shift()!);
      rowArea += next.area;
    }
    // Place the row along the short side.
    const horizontal = rect.w >= rect.h; // row is a column on the left
    const thickness = rowArea / short;
    let offset = 0;
    for (const r of row) {
      const length = r.area / thickness;
      if (horizontal) out.push({ item: r.item, x: rect.x, y: rect.y + offset, w: thickness, h: length });
      else out.push({ item: r.item, x: rect.x + offset, y: rect.y, w: length, h: thickness });
      offset += length;
    }
    rect = horizontal
      ? { x: rect.x + thickness, y: rect.y, w: rect.w - thickness, h: rect.h }
      : { x: rect.x, y: rect.y + thickness, w: rect.w, h: rect.h - thickness };
  }
  return out;
}

function worst(areas: number[], sum: number, short: number): number {
  const max = Math.max(...areas);
  const min = Math.min(...areas);
  const s2 = short * short;
  const sum2 = sum * sum;
  return Math.max((s2 * max) / sum2, sum2 / (s2 * min));
}

/** Keeps the largest items and folds the rest into one "other" entry so the
 *  map stays legible (dataviz: no unreadable slivers). */
export function foldSmall<T>(items: T[], size: (t: T) => number, maxItems: number, minShare: number): { shown: T[]; other: number } {
  const total = items.reduce((s, t) => s + size(t), 0);
  const shown: T[] = [];
  let other = 0;
  for (const item of items) {
    if (shown.length < maxItems && size(item) / (total || 1) >= minShare) shown.push(item);
    else other += size(item);
  }
  return { shown, other };
}
