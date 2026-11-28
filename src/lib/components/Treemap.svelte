<script lang="ts">
  // One folder level as a size-proportional treemap on a canvas (SVG is too
  // slow past a few thousand rectangles). Cells are tinted by tier with a
  // solid tier strip; labels use text colors, never the tier color.
  import { foldSmall, squarify, type Placed } from '../treemap';
  import { formatBytes } from '../format';
  import { TIERS } from '../tiers';
  import type { NodeView, Tier } from '../types';

  interface Cell {
    id: number | null;
    name: string;
    size: number;
    tier: Tier;
    kind: string;
    node: NodeView | null;
  }

  let {
    items,
    smallBytes = 0,
    smallFiles = 0,
    moreBytes = 0,
    selectedId = null,
    onselect,
    ondrill,
  }: {
    items: NodeView[];
    smallBytes?: number;
    smallFiles?: number;
    moreBytes?: number;
    selectedId?: number | null;
    onselect: (node: NodeView) => void;
    ondrill: (node: NodeView) => void;
  } = $props();

  let host: HTMLDivElement | undefined = $state();
  let canvas: HTMLCanvasElement | undefined = $state();
  let width = $state(0);
  let height = $state(0);
  let hover: Placed<Cell> | null = $state.raw(null);
  let mouse = $state({ x: 0, y: 0 });
  let theme = $state(0);

  const cells = $derived.by((): Cell[] => {
    const nodes = items.filter((n) => n.size > 0);
    const { shown, other } = foldSmall(nodes, (n) => n.size, 120, 0.0015);
    const out: Cell[] = shown.map((n) => ({ id: n.id, name: n.name, size: n.size, tier: n.tier, kind: n.kind, node: n }));
    const rest = other + moreBytes;
    if (smallBytes > 0) out.push({ id: null, name: `${smallFiles.toLocaleString()} small files`, size: smallBytes, tier: 'UNKNOWN', kind: 'small', node: null });
    if (rest > 0) out.push({ id: null, name: 'Other items', size: rest, tier: 'UNKNOWN', kind: 'other', node: null });
    return out.sort((a, b) => b.size - a.size);
  });

  const placed = $derived(squarify(cells, (c) => c.size, { x: 0, y: 0, w: width, h: height }));

  $effect(() => {
    if (!host) return;
    const ro = new ResizeObserver(() => {
      width = host!.clientWidth;
      height = host!.clientHeight;
    });
    ro.observe(host);
    const mq = matchMedia('(prefers-color-scheme: dark)');
    const onTheme = () => theme++;
    mq.addEventListener('change', onTheme);
    return () => {
      ro.disconnect();
      mq.removeEventListener('change', onTheme);
    };
  });

  function css(name: string): string {
    return getComputedStyle(document.documentElement).getPropertyValue(name).trim() || '#888';
  }

  function tierVar(t: Tier): string {
    return TIERS[t].color.replace('var(', '').replace(')', '');
  }

  $effect(() => {
    void theme;
    const c = canvas;
    if (!c || width === 0 || height === 0) return;
    const dpr = window.devicePixelRatio || 1;
    c.width = Math.round(width * dpr);
    c.height = Math.round(height * dpr);
    const ctx = c.getContext('2d');
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, width, height);
    const surface = css('--surface');
    const text = css('--text');
    const text2 = css('--text-2');
    const accent = css('--accent');
    const gap = 2; // surface gap between fills (dataviz mark spec)
    for (const p of placed) {
      const x = p.x + gap / 2;
      const y = p.y + gap / 2;
      const w = Math.max(0, p.w - gap);
      const h = Math.max(0, p.h - gap);
      if (w < 1 || h < 1) continue;
      const tc = css(tierVar(p.item.tier));
      const isHover = hover?.item === p.item;
      ctx.save();
      ctx.beginPath();
      ctx.roundRect(x, y, w, h, Math.min(4, w / 2, h / 2));
      ctx.clip();
      ctx.fillStyle = surface;
      ctx.fillRect(x, y, w, h);
      ctx.globalAlpha = p.item.kind === 'small' || p.item.kind === 'other' ? 0.1 : isHover ? 0.42 : 0.28;
      ctx.fillStyle = tc;
      ctx.fillRect(x, y, w, h);
      ctx.globalAlpha = 1;
      ctx.fillStyle = tc;
      ctx.fillRect(x, y, w, Math.min(3, h));
      ctx.restore();
      if (p.item.id !== null && p.item.id === selectedId) {
        ctx.strokeStyle = accent;
        ctx.lineWidth = 2;
        ctx.beginPath();
        ctx.roundRect(x + 1, y + 1, w - 2, h - 2, 4);
        ctx.stroke();
      }
      // Labels only where they fit.
      if (w > 64 && h > 34) {
        ctx.fillStyle = text;
        ctx.font = '600 12.5px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
        const name = ellipsize(ctx, p.item.name, w - 16);
        ctx.fillText(name, x + 8, y + 20);
        if (h > 52) {
          ctx.fillStyle = text2;
          ctx.font = '12px "Segoe UI Variable Text", "Segoe UI", system-ui, sans-serif';
          ctx.fillText(formatBytes(p.item.size), x + 8, y + 37);
        }
      }
    }
  });

  function ellipsize(ctx: CanvasRenderingContext2D, s: string, max: number): string {
    if (ctx.measureText(s).width <= max) return s;
    let lo = 0;
    let hi = s.length;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (ctx.measureText(s.slice(0, mid) + '…').width <= max) lo = mid;
      else hi = mid - 1;
    }
    return lo > 0 ? s.slice(0, lo) + '…' : '';
  }

  function hit(e: MouseEvent): Placed<Cell> | null {
    const r = canvas!.getBoundingClientRect();
    const x = e.clientX - r.left;
    const y = e.clientY - r.top;
    mouse = { x, y };
    return placed.find((p) => x >= p.x && x < p.x + p.w && y >= p.y && y < p.y + p.h) ?? null;
  }
</script>

<div class="host" bind:this={host} role="img" aria-label="Treemap of this folder: {cells.length} items. The list below has the same items.">
  <canvas
    bind:this={canvas}
    style:width="{width}px"
    style:height="{height}px"
    aria-hidden="true"
    onmousemove={(e) => (hover = hit(e))}
    onmouseleave={() => (hover = null)}
    onclick={(e) => {
      const p = hit(e);
      if (p?.item.node) onselect(p.item.node);
    }}
    ondblclick={(e) => {
      const p = hit(e);
      if (p?.item.node && (p.item.kind === 'dir')) ondrill(p.item.node);
    }}
  ></canvas>
  {#if hover}
    <div
      class="tip"
      style:left="{Math.min(mouse.x + 14, width - 230)}px"
      style:top="{Math.min(mouse.y + 14, height - 70)}px"
    >
      <strong>{hover.item.name}</strong>
      <span class="num">{formatBytes(hover.item.size)}</span>
      <span class="tier"><span class="dot" style:background={TIERS[hover.item.tier].color}></span>{TIERS[hover.item.tier].label}</span>
      {#if hover.item.kind === 'dir'}<span class="hint">Double-click to open</span>{/if}
    </div>
  {/if}
</div>

<style>
  .host {
    position: relative;
    width: 100%;
    height: 100%;
    min-height: 120px;
    overflow: hidden;
  }
  /* Out of the layout flow, so the canvas never props its container open
     (which would stop the ResizeObserver from ever seeing it shrink). */
  canvas {
    position: absolute;
    inset: 0;
    display: block;
    cursor: pointer;
  }
  .tip {
    position: absolute;
    display: grid;
    gap: 2px;
    width: 220px;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--surface);
    border: 1px solid var(--border);
    box-shadow: var(--shadow-lg);
    pointer-events: none;
    font-size: 12.5px;
    z-index: 4;
  }
  .tip strong {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .tier {
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--text-2);
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
  }
  .hint {
    color: var(--text-3);
    font-size: 11.5px;
  }
</style>
