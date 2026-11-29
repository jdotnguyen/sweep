<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import { api } from '../api';
  import { formatBytes } from '../format';
  import type { HistoryEntry, HistorySummary, ItemStatus } from '../types';

  let list = $state<HistorySummary[]>([]);
  let loaded = $state(false);
  let open = $state<HistoryEntry | null>(null);

  onMount(async () => {
    list = await api.historyList();
    loaded = true;
    if (list.length) await show(list[0].id);
  });

  async function show(id: string) {
    open = await api.historyGet(id);
  }

  function when(ts: number): string {
    return new Date(ts * 1000).toLocaleString('en-US', { dateStyle: 'medium', timeStyle: 'short' });
  }

  const STATUS: Record<ItemStatus, string> = {
    removed: 'Removed',
    partial: 'Partly removed',
    skipped: 'Skipped',
    notStarted: 'Not started',
  };
</script>

<ViewHeader title="History" subtitle="Every cleanup Sweep has done on this PC. Stored only here — never sent anywhere." />

<div class="body">
  {#if loaded && list.length === 0}
    <div class="card empty">
      <Icon name="history" size={26} />
      <h2>No cleanups yet</h2>
      <p class="muted">When you clean something, it's recorded here with where it went and how to get it back.</p>
    </div>
  {:else}
    <ul class="list card" aria-label="Past cleanups">
      {#each list as h (h.id)}
        <li>
          <button class:active={open?.id === h.id} onclick={() => show(h.id)} data-testid="history-entry">
            <span class="date">{when(h.finished)}</span>
            <span class="freed num">{formatBytes(h.freed)}</span>
            <span class="faint small">
              {h.items} {h.items === 1 ? 'item' : 'items'} · {h.destination === 'permanent' ? 'Permanent' : 'Recycle Bin'}{h.stopped ? ' · stopped' : ''}
            </span>
          </button>
        </li>
      {/each}
    </ul>

    {#if open}
      {@const o = open.outcome}
      <section class="card detail" aria-label="Cleanup details">
        <header>
          <div>
            <h2>{formatBytes(o.freed)} freed</h2>
            <p class="muted">{when(o.finished)} · {o.removed} removed{o.partial ? ` · ${o.partial} partly` : ''}{o.skipped ? ` · ${o.skipped} skipped` : ''}{o.notStarted ? ` · ${o.notStarted} not started` : ''}</p>
          </div>
          {#if o.items.some((i) => i.destination === 'recycleBin' && i.freed > 0)}
            <button class="btn" onclick={() => api.openRecycleBin()}><Icon name="trash" size={15} /> Open Recycle Bin</button>
          {/if}
        </header>
        <ul class="items">
          {#each o.items as r (r.path)}
            <li>
              <div class="top">
                <span class="name">{r.name}</span>
                <span class="status s-{r.status.kind}">{STATUS[r.status.kind]}</span>
                <span class="num">{formatBytes(r.freed)}</span>
              </div>
              <p class="mono faint path"><span class="lbl">Original location</span> {r.path}</p>
              {#if r.freed > 0}
                {#if r.destination === 'recycleBin'}
                  <p class="restore"><Icon name="refresh" size={13} /> Restore it from the Recycle Bin.</p>
                {:else}
                  <p class="restore no">
                    <Icon name="alert" size={13} /> Cannot be restored by Sweep.{#if r.restore}&nbsp;{r.restore}{/if}
                  </p>
                {/if}
              {/if}
            </li>
          {/each}
        </ul>
      </section>
    {/if}
  {/if}
</div>

<style>
  .body {
    padding: 0 32px 32px;
    display: grid;
    grid-template-columns: 300px minmax(0, 1fr);
    gap: 16px;
    align-items: start;
  }
  .empty {
    grid-column: 1 / -1;
    padding: 40px;
    display: grid;
    gap: 8px;
    justify-items: center;
    text-align: center;
  }
  .list {
    list-style: none;
    margin: 0;
    padding: 6px;
  }
  .list button {
    width: 100%;
    display: grid;
    gap: 2px;
    text-align: left;
    padding: 10px 12px;
    border: none;
    border-radius: 8px;
    background: none;
    cursor: pointer;
  }
  .list button:hover {
    background: var(--surface-2);
  }
  .list button.active {
    background: var(--accent-soft);
  }
  .date {
    font-weight: 600;
  }
  .freed {
    font-family: var(--font-display);
    font-size: 18px;
    font-weight: 700;
  }
  .small {
    font-size: 12.5px;
  }
  .detail header {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 12px;
    padding: 16px 18px;
    border-bottom: 1px solid var(--border);
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 0 18px;
  }
  .items li {
    padding: 12px 0;
    border-bottom: 1px solid var(--border);
    display: grid;
    gap: 3px;
  }
  .items li:last-child {
    border-bottom: none;
  }
  .top {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .name {
    font-weight: 620;
    flex: 1;
  }
  .status {
    font-size: 12px;
    font-weight: 650;
  }
  .s-removed {
    color: var(--tier-safe);
  }
  .s-partial {
    color: var(--warn-text);
  }
  .s-skipped {
    color: var(--danger-text);
  }
  .s-notStarted {
    color: var(--text-3);
  }
  .path {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .lbl {
    font-family: var(--font);
    font-size: 11px;
    text-transform: uppercase;
    letter-spacing: 0.04em;
    margin-right: 6px;
  }
  .restore {
    display: flex;
    gap: 6px;
    align-items: center;
    font-size: 12.5px;
    color: var(--text-2);
  }
  .restore.no {
    color: var(--danger-text);
  }
</style>
