<script lang="ts">
  // A drive's used and free space as one bar. Optional segments mark what
  // Sweep found reclaimable, by tier, as part of the used space.
  import { formatBytes } from '../format';

  interface Segment {
    label: string;
    bytes: number;
    color: string;
  }

  let {
    total,
    free,
    segments = [],
    height = 10,
  }: { total: number; free: number; segments?: Segment[]; height?: number } = $props();

  const used = $derived(Math.max(0, total - free));
  const pct = (b: number) => (total > 0 ? (b / total) * 100 : 0);
  const segTotal = $derived(segments.reduce((s, x) => s + x.bytes, 0));
  let hover: Segment | null = $state(null);
</script>

<div class="wrap">
  <div
    class="bar"
    style:height="{height}px"
    role="img"
    aria-label="{formatBytes(used)} used of {formatBytes(total)}, {formatBytes(free)} free"
  >
    <div class="used" style:width="{pct(used - segTotal)}%"></div>
    {#each segments as seg (seg.label)}
      {#if seg.bytes > 0}
        <div
          class="seg"
          role="presentation"
          style:width="{pct(seg.bytes)}%"
          style:background={seg.color}
          onmouseenter={() => (hover = seg)}
          onmouseleave={() => (hover = null)}
        ></div>
      {/if}
    {/each}
  </div>
  {#if hover}
    <div class="tip">{hover.label}: <b class="num">{formatBytes(hover.bytes)}</b></div>
  {/if}
</div>

<style>
  .wrap {
    position: relative;
  }
  .bar {
    display: flex;
    width: 100%;
    gap: 2px;
    border-radius: 999px;
    overflow: hidden;
    background: var(--surface-3);
  }
  .used {
    background: color-mix(in srgb, var(--text-2) 55%, var(--surface-3));
    border-radius: 999px 0 0 999px;
  }
  .seg {
    min-width: 3px;
    cursor: default;
  }
  .seg:last-child {
    border-radius: 0 4px 4px 0;
  }
  .tip {
    position: absolute;
    top: calc(100% + 6px);
    left: 0;
    padding: 4px 8px;
    border-radius: 6px;
    background: var(--text);
    color: var(--surface);
    font-size: 12px;
    white-space: nowrap;
    pointer-events: none;
    z-index: 5;
  }
</style>
