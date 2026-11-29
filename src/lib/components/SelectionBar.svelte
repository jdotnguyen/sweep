<script lang="ts">
  import Icon from './Icon.svelte';
  import { app } from '../state.svelte';
  import { formatBytes } from '../format';

  const count = $derived(app.selection.count);
</script>

<div class="bar" class:empty={count === 0} data-testid="selection-bar">
  {#if count === 0}
    <span class="faint"><Icon name="info" size={15} /> Select items to clean. Nothing is selected for you.</span>
  {:else}
    <div class="summary">
      <span class="count num">{count} {count === 1 ? 'item' : 'items'} selected</span>
      <span class="total num" data-testid="selected-total">{formatBytes(app.selection.total)}</span>
    </div>
    <div class="actions">
      <button class="btn ghost small" onclick={() => app.selection.clear()}>Clear</button>
      <button class="btn primary" onclick={() => (app.reviewing = true)}>
        Review &amp; Clean <Icon name="arrow" size={16} />
      </button>
    </div>
  {/if}
</div>

<style>
  .bar {
    flex: none;
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 16px;
    min-height: 60px;
    padding: 10px 24px;
    border-top: 1px solid var(--border);
    background: color-mix(in srgb, var(--surface) 92%, transparent);
    backdrop-filter: blur(8px);
  }
  .bar.empty {
    font-size: 13px;
  }
  .bar.empty span {
    display: flex;
    gap: 7px;
    align-items: center;
  }
  .summary {
    display: flex;
    align-items: baseline;
    gap: 14px;
  }
  .count {
    color: var(--text-2);
    font-weight: 560;
  }
  .total {
    font-family: var(--font-display);
    font-size: 20px;
    font-weight: 700;
  }
  .actions {
    display: flex;
    gap: 8px;
  }
</style>
