<script lang="ts" generics="T">
  // Renders only the rows in view (plus a small overscan), so lists of
  // hundreds of thousands of items scroll smoothly (task 4.8).
  import type { Snippet } from 'svelte';

  let {
    items,
    rowHeight = 44,
    overscan = 8,
    row,
    label = 'List',
  }: { items: T[]; rowHeight?: number; overscan?: number; row: Snippet<[T, number]>; label?: string } = $props();

  let viewport: HTMLDivElement | undefined = $state();
  let scrollTop = $state(0);
  let height = $state(600);

  const start = $derived(Math.max(0, Math.floor(scrollTop / rowHeight) - overscan));
  const end = $derived(Math.min(items.length, Math.ceil((scrollTop + height) / rowHeight) + overscan));
  const visible = $derived(items.slice(start, end));

  $effect(() => {
    if (!viewport) return;
    const ro = new ResizeObserver(() => (height = viewport!.clientHeight || 600));
    ro.observe(viewport);
    return () => ro.disconnect();
  });

  // A new list starts at the top.
  $effect(() => {
    void items;
    if (viewport) viewport.scrollTop = 0;
    scrollTop = 0;
  });
</script>

<div
  class="viewport"
  bind:this={viewport}
  onscroll={() => (scrollTop = viewport!.scrollTop)}
  role="list"
  aria-label={label}
  data-total={items.length}
>
  <div class="spacer" style:height="{items.length * rowHeight}px">
    <div class="rows" style:transform="translateY({start * rowHeight}px)">
      {#each visible as item, i (start + i)}
        <div class="row" role="listitem" style:height="{rowHeight}px">
          {@render row(item, start + i)}
        </div>
      {/each}
    </div>
  </div>
</div>

<style>
  .viewport {
    overflow-y: auto;
    height: 100%;
    contain: strict;
  }
  .spacer {
    position: relative;
  }
  .rows {
    position: absolute;
    inset: 0 0 auto 0;
    will-change: transform;
  }
  .row {
    display: flex;
    align-items: stretch;
  }
</style>
