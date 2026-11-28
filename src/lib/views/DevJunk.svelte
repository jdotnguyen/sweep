<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes, formatDate } from '../format';
  import { nativeTool, NATIVE_TOOLS } from '../tiers';
  import type { DevGroup } from '../types';

  let groups: DevGroup[] = $state([]);
  let loaded = $state(false);
  let staleOnly = $state(false);

  onMount(async () => {
    groups = await api.getDevJunk();
    loaded = true;
  });

  const shown = $derived(staleOnly ? groups.filter((g) => g.stale) : groups);
  const total = $derived(groups.reduce((s, g) => s + g.size, 0));
  const staleTotal = $derived(groups.filter((g) => g.stale).reduce((s, g) => s + g.size, 0));

  function selectGroup(g: DevGroup) {
    const items = g.items.filter((i) => i.deletable);
    const all = items.every((i) => app.selection.covers(i));
    for (const i of items) {
      if (all) app.selection.remove(i.id);
      else app.selection.add(i, 'dev');
    }
  }

  function ago(seconds: number): string {
    const days = Math.floor((Date.now() / 1000 - seconds) / 86400);
    if (days < 1) return 'today';
    if (days < 30) return `${days} days ago`;
    if (days < 365) return `${Math.floor(days / 30)} months ago`;
    return `${(days / 365).toFixed(1)} years ago`;
  }
</script>

<ViewHeader
  title="Dev Junk"
  subtitle="Build output and package caches from your projects. All of it can be rebuilt — the cost is time on your next build."
>
  {#snippet actions()}
    <label class="toggle">
      <input type="checkbox" bind:checked={staleOnly} />
      Only stale projects <span class="faint">(untouched for 90+ days)</span>
    </label>
  {/snippet}
</ViewHeader>

<div class="body">
  {#if loaded && groups.length}
    <div class="summary">
      <div class="card stat"><span class="faint">Developer files found</span><strong class="num">{formatBytes(total)}</strong></div>
      <div class="card stat"><span class="faint">In stale projects</span><strong class="num">{formatBytes(staleTotal)}</strong></div>
    </div>
  {:else if loaded}
    <div class="card empty">
      <Icon name="code" size={26} />
      <h2>No developer files found</h2>
      <p class="muted">Sweep looks for node_modules, Rust target folders, package caches and SDKs next to their project files.</p>
    </div>
  {/if}

  {#each shown as g (g.title + (g.path ?? ''))}
    {@const deletable = g.items.filter((i) => i.deletable)}
    {@const allSel = deletable.length > 0 && deletable.every((i) => app.selection.covers(i))}
    <section class="card project" data-stale={g.stale}>
      <header>
        <input
          type="checkbox"
          aria-label="Select everything in {g.title}"
          checked={allSel}
          disabled={!deletable.length}
          onchange={() => selectGroup(g)}
        />
        <div class="ptitle">
          <h2><Icon name={g.isProject ? 'folder' : 'package'} size={17} /> {g.title}</h2>
          {#if g.path}<p class="mono faint" title={g.path}>{g.path}</p>{/if}
        </div>
        {#if g.isProject}
          <span class="when" title={formatDate(g.modified)}>
            {#if g.stale}<span class="stale">Stale</span>{/if}
            <span class="faint">Last changed {ago(g.modified)}</span>
          </span>
        {/if}
        <strong class="num">{formatBytes(g.size)}</strong>
      </header>
      <ul>
        {#each g.items as item (item.id)}
          {@const tool = nativeTool(item.action)}
          <li>
            {#if item.deletable}
              <input type="checkbox" aria-label="Select {item.name}" checked={app.selection.covers(item)} onchange={() => app.selection.toggle(item, 'dev')} />
            {:else}
              <span class="nocheck"><Icon name="tool" size={14} /></span>
            {/if}
            <button class="iname" onclick={() => app.inspect(item.id)}>
              <span>{g.isProject ? item.name : item.ruleName}</span>
              {#if !g.isProject}<span class="mono faint ipath">{item.path}</span>{/if}
            </button>
            <TierBadge tier={item.tier} compact />
            {#if tool}
              <button class="btn small" onclick={() => (app.nativeRequest = { tool, node: item })}><Icon name="tool" size={13} />{NATIVE_TOOLS[tool]?.label}</button>
            {:else}
              <span></span>
            {/if}
            <span class="num isize">{formatBytes(item.size)}</span>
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
  .toggle {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    cursor: pointer;
  }
  .summary {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 260px));
    gap: 14px;
  }
  .stat {
    padding: 14px 18px;
    display: grid;
    gap: 2px;
    font-size: 12.5px;
  }
  .stat strong {
    font-family: var(--font-display);
    font-size: 24px;
  }
  .empty {
    padding: 40px;
    display: grid;
    gap: 8px;
    justify-items: center;
    text-align: center;
  }
  .project header {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto 90px;
    gap: 14px;
    align-items: center;
    padding: 14px 18px;
    border-bottom: 1px solid var(--border);
  }
  .project[data-stale='true'] header {
    background: linear-gradient(90deg, color-mix(in srgb, var(--tier-caution) 10%, transparent), transparent 50%);
  }
  .ptitle {
    min-width: 0;
  }
  .ptitle h2 {
    font-size: 15px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .ptitle p {
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    margin-top: 2px;
  }
  .when {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 12.5px;
  }
  .stale {
    font-size: 11px;
    font-weight: 700;
    letter-spacing: 0.03em;
    text-transform: uppercase;
    padding: 2px 7px;
    border-radius: 999px;
    background: var(--warn-soft);
    color: var(--warn-text);
  }
  header strong {
    text-align: right;
    font-size: 15px;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 4px 0;
  }
  li {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) auto auto 90px;
    gap: 14px;
    align-items: center;
    padding: 7px 18px;
  }
  li:hover {
    background: var(--surface-2);
  }
  .nocheck {
    color: var(--text-3);
  }
  .iname {
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
    display: grid;
    min-width: 0;
    font-weight: 560;
  }
  .iname:hover span:first-child {
    color: var(--accent);
  }
  .ipath {
    font-size: 11.5px;
    font-weight: 400;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .isize {
    text-align: right;
    font-weight: 620;
  }
</style>
