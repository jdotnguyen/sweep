<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes } from '../format';
  import { NATIVE_TOOLS, nativeTool, tierRank } from '../tiers';
  import type { CleanupGroup, CleanupRow, NodeView } from '../types';

  let groups: CleanupGroup[] = $state([]);
  let loaded = $state(false);
  let sort: 'size' | 'tier' = $state('size');
  let open = $state(new Set<string>());

  onMount(async () => {
    groups = await api.getCleanupGroups();
    loaded = true;
  });

  const sorted = $derived(
    groups.map((g) => ({
      ...g,
      rows: [...g.rows].sort((a, b) =>
        sort === 'size' ? b.size - a.size : tierRank(a.tier) - tierRank(b.tier) || b.size - a.size,
      ),
    })),
  );

  const deletableLocations = (row: CleanupRow) => row.locations.filter((l) => l.deletable);

  function rowState(row: CleanupRow): 'all' | 'some' | 'none' {
    const locs = deletableLocations(row);
    const n = locs.filter((l) => app.selection.covers(l)).length;
    return n === 0 ? 'none' : n === locs.length ? 'all' : 'some';
  }

  function toggleRow(row: CleanupRow) {
    const state = rowState(row);
    for (const l of deletableLocations(row)) {
      if (state === 'all') app.selection.remove(l.id);
      else app.selection.add(l, 'cleanup');
    }
  }

  /** A category checkbox selects only its SAFE and SAFE* rows (spec: cleanup-review). */
  const categoryRows = (g: CleanupGroup) => g.rows.filter((r) => r.deletable && (r.tier === 'SAFE' || r.tier === 'SAFE*'));

  function categoryState(g: CleanupGroup): 'all' | 'some' | 'none' {
    const rows = categoryRows(g);
    if (!rows.length) return 'none';
    const states = rows.map(rowState);
    if (states.every((s) => s === 'all')) return 'all';
    return states.some((s) => s !== 'none') ? 'some' : 'none';
  }

  function toggleCategory(g: CleanupGroup) {
    const all = categoryState(g) === 'all';
    for (const row of categoryRows(g)) {
      for (const l of deletableLocations(row)) {
        if (all) app.selection.remove(l.id);
        else app.selection.add(l, 'cleanup');
      }
    }
  }

  function toggleOpen(id: string) {
    const next = new Set(open);
    if (next.has(id)) next.delete(id);
    else next.add(id);
    open = next;
  }

  function toggleLocation(l: NodeView) {
    app.selection.toggle(l, 'cleanup');
  }

  const rows = $derived(groups.flatMap((g) => g.rows));
  const cleanable = $derived(rows.filter((r) => r.deletable).reduce((s, r) => s + r.size, 0));
  const viaTools = $derived(rows.filter((r) => !r.deletable).reduce((s, r) => s + r.size, 0));
</script>

<ViewHeader
  title="Smart Cleanup"
  subtitle="Everything Sweep recognizes, grouped by what it is. Check what you want gone — you'll review it before anything happens."
>
  {#snippet actions()}
    <label class="sort">
      <span class="faint">Sort by</span>
      <select bind:value={sort} aria-label="Sort by">
        <option value="size">Size</option>
        <option value="tier">Safety</option>
      </select>
    </label>
  {/snippet}
</ViewHeader>

<div class="body">
  {#if loaded && groups.length === 0}
    <div class="card empty">
      <Icon name="check" size={28} />
      <h2>Nothing recognized here</h2>
      <p class="muted">Sweep didn't find any known caches or leftovers in this scan. Try Explorer or Large Files.</p>
    </div>
  {/if}

  {#if loaded && groups.length}
    <p class="faint found num" data-testid="cleanup-summary">
      {formatBytes(cleanable)} Sweep can clean{#if viaTools > 0}&nbsp;· {formatBytes(viaTools)} handled by Windows tools{/if} · {rows.length} kinds of items
    </p>
  {/if}

  {#each sorted as g (g.category)}
    {@const cs = categoryState(g)}
    <section class="card group" aria-label={g.label}>
      <header class="ghead">
        <input
          type="checkbox"
          aria-label="Select all safe items in {g.label}"
          checked={cs === 'all'}
          indeterminate={cs === 'some'}
          disabled={categoryRows(g).length === 0}
          onchange={() => toggleCategory(g)}
        />
        <h2>{g.label}</h2>
        <span class="gsize num">{formatBytes(g.size)}</span>
      </header>

      <ul class="rows">
        {#each g.rows as row (row.ruleId)}
          {@const rs = rowState(row)}
          {@const tool = nativeTool(row.action)}
          {@const expanded = open.has(row.ruleId)}
          <li class="row" class:selected={rs !== 'none'} data-rule={row.ruleId}>
            <div class="line">
              {#if row.deletable}
                <input
                  type="checkbox"
                  aria-label="Select {row.name}"
                  checked={rs === 'all'}
                  indeterminate={rs === 'some'}
                  onchange={() => toggleRow(row)}
                />
              {:else}
                <span class="nocheck" title="Cleaned with a Windows tool, not deleted by Sweep"><Icon name="tool" size={15} /></span>
              {/if}
              <button class="name" onclick={() => app.inspect(row.locations[0].id)}>
                <span class="title">{row.name}</span>
                {#if row.needsAdmin}<span class="admin" title="Needs administrator permission"><Icon name="shield" size={13} /> Admin</span>{/if}
              </button>
              <TierBadge tier={row.tier} />
              <button
                class="locs btn ghost small"
                aria-expanded={expanded}
                onclick={() => toggleOpen(row.ruleId)}
                disabled={row.locations.length < 2}
              >
                {row.locations.length} {row.locations.length === 1 ? 'location' : 'locations'}
                {#if row.locations.length > 1}<Icon name={expanded ? 'chevron-down' : 'chevron-right'} size={14} />{/if}
              </button>
              <span class="size num">{formatBytes(row.size)}</span>
              {#if tool}
                <button class="btn small" onclick={() => (app.nativeRequest = { tool, node: row.locations[0] })}>
                  <Icon name="tool" size={14} /> {NATIVE_TOOLS[tool]?.label ?? 'Windows tool'}
                </button>
              {:else}
                <button class="btn ghost small info" aria-label="About {row.name}" onclick={() => app.inspect(row.locations[0].id)}>
                  <Icon name="info" size={16} />
                </button>
              {/if}
            </div>
            {#if row.locations.length === 1}
              <p class="path mono faint" title={row.locations[0].path}>{row.locations[0].path}</p>
            {/if}
            {#if expanded}
              <ul class="locations">
                {#each row.locations as l (l.id)}
                  <li>
                    <input
                      type="checkbox"
                      aria-label="Select {l.path}"
                      checked={app.selection.covers(l)}
                      disabled={!l.deletable}
                      onchange={() => toggleLocation(l)}
                    />
                    <button class="lpath mono" onclick={() => app.inspect(l.id)} title={l.path}>{l.path}</button>
                    <span class="num lsize">{formatBytes(l.size)}</span>
                  </li>
                {/each}
              </ul>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/each}
</div>

<style>
  .body {
    padding: 0 32px 32px;
    display: grid;
    gap: 14px;
  }
  .found {
    font-size: 12.5px;
    margin-top: -6px;
  }
  .sort {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
  }
  select {
    height: 32px;
    padding: 0 8px;
    border-radius: 8px;
    border: 1px solid var(--border-strong);
    background: var(--surface);
    color: var(--text);
    font: inherit;
  }
  .empty {
    padding: 40px;
    display: grid;
    justify-items: center;
    gap: 8px;
    text-align: center;
    color: var(--tier-safe);
  }
  .empty h2,
  .empty p {
    color: var(--text);
  }
  .group {
    overflow: hidden;
  }
  .ghead {
    display: flex;
    align-items: center;
    gap: 12px;
    padding: 14px 18px;
    background: var(--surface-2);
    border-bottom: 1px solid var(--border);
  }
  .ghead h2 {
    font-size: 15px;
    flex: 1;
  }
  .gsize {
    font-weight: 700;
    font-size: 15px;
  }
  .rows {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .row {
    padding: 10px 18px;
    border-bottom: 1px solid var(--border);
  }
  .row:last-child {
    border-bottom: none;
  }
  .row.selected {
    background: color-mix(in srgb, var(--accent) 5%, transparent);
  }
  .line {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto 130px 86px auto;
    gap: 14px;
    align-items: center;
  }
  .nocheck {
    color: var(--text-3);
    display: grid;
    place-items: center;
  }
  .name {
    display: flex;
    align-items: center;
    gap: 8px;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
    min-width: 0;
  }
  .title {
    font-weight: 600;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .name:hover .title {
    color: var(--accent);
  }
  .admin {
    display: inline-flex;
    gap: 3px;
    align-items: center;
    font-size: 11px;
    color: var(--text-3);
    font-weight: 600;
  }
  .locs {
    justify-self: start;
    color: var(--text-2);
  }
  .locs:disabled {
    opacity: 1;
    cursor: default;
  }
  .size {
    text-align: right;
    font-weight: 650;
  }
  .info {
    width: 30px;
    padding: 0;
    color: var(--text-3);
  }
  .path {
    margin: 3px 0 0 32px;
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .locations {
    list-style: none;
    margin: 8px 0 2px 32px;
    padding: 6px 10px;
    border-radius: 8px;
    background: var(--surface-2);
    display: grid;
    gap: 2px;
  }
  .locations li {
    display: grid;
    grid-template-columns: 18px 1fr 80px;
    gap: 10px;
    align-items: center;
    padding: 4px 0;
  }
  .lpath {
    border: none;
    background: none;
    text-align: left;
    padding: 0;
    color: var(--text-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    cursor: pointer;
    font-size: 12px;
  }
  .lpath:hover {
    color: var(--accent);
  }
  .lsize {
    text-align: right;
    font-size: 13px;
  }
</style>
