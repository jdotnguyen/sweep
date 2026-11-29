<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import Treemap from '../components/Treemap.svelte';
  import VirtualList from '../components/VirtualList.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes, formatDate } from '../format';
  import { TIERS, TIER_ORDER } from '../tiers';
  import type { Children, NodeView } from '../types';

  let data = $state<Children | null>(null);

  $effect(() => {
    const id = app.explorerId;
    void api.getChildren(id).then((c) => {
      if (app.explorerId === id) data = c;
    });
  });

  function open(node: NodeView) {
    if (node.kind === 'dir') app.explore(node.id);
  }

  // Opening the details panel narrows the view. On a folder, wait a moment
  // so a double-click is not split across two layouts (its second click
  // would land on a different spot and the folder would not open).
  let pending: ReturnType<typeof setTimeout> | undefined;
  function select(node: NodeView) {
    clearTimeout(pending);
    if (node.kind !== 'dir') {
      app.inspect(node.id);
      return;
    }
    pending = setTimeout(() => app.inspect(node.id), 220);
  }
  function drill(node: NodeView) {
    clearTimeout(pending);
    open(node);
  }
  $effect(() => () => clearTimeout(pending));

  function icon(n: NodeView): string {
    if (n.kind === 'link') return 'link';
    if (n.kind === 'inaccessible') return 'lock';
    return n.kind === 'file' ? 'file' : 'folder';
  }

  const parentSize = $derived(data ? Math.max(1, data.node.size) : 1);
</script>

<div class="explorer">
  <header class="top">
    <nav class="crumbs" aria-label="Breadcrumb">
      {#if data}
        {#if data.breadcrumb.length > 1}
          <button class="btn ghost small up" aria-label="Up one folder" onclick={() => app.explore(data!.breadcrumb[data!.breadcrumb.length - 2].id)}>
            <Icon name="up" size={15} />
          </button>
        {/if}
        <ol>
          {#each data.breadcrumb as c, i (c.id)}
            <li>
              {#if i > 0}<Icon name="chevron-right" size={13} class="sep" />{/if}
              <button class:current={i === data.breadcrumb.length - 1} onclick={() => app.explore(c.id)}>{c.name}</button>
            </li>
          {/each}
        </ol>
      {/if}
    </nav>
    {#if data}
      <div class="here">
        <strong class="num">{formatBytes(data.node.size)}</strong>
        <TierBadge tier={data.node.tier} />
        <button class="btn ghost small" onclick={() => app.inspect(data!.node.id)} aria-label="About this folder"><Icon name="info" size={16} /></button>
      </div>
    {/if}
  </header>

  {#if data}
    <div class="map card">
      <Treemap
        items={data.children}
        smallBytes={data.node.smallBytes}
        smallFiles={data.node.smallFiles}
        moreBytes={data.moreBytes}
        selectedId={app.infoId}
        onselect={select}
        ondrill={drill}
      />
    </div>
    <ul class="legend" aria-label="Legend">
      {#each TIER_ORDER as t (t)}
        <li><span class="sw" style:background={TIERS[t].color}></span>{TIERS[t].label}</li>
      {/each}
    </ul>

    <div class="list card">
      <div class="lhead">
        <span></span><span>Name</span><span>Safety</span><span>Modified</span><span class="r">Size</span>
      </div>
      <div class="lbody">
        <VirtualList items={data.children} rowHeight={42} label="Folder contents">
          {#snippet row(n: NodeView)}
            <div class="lrow" class:active={app.infoId === n.id} data-id={n.id}>
              <input
                type="checkbox"
                aria-label="Select {n.name}"
                checked={app.selection.covers(n)}
                disabled={!n.deletable}
                title={n.deletable ? '' : 'Sweep never deletes this'}
                onchange={() => app.selection.toggle(n, 'explorer')}
              />
              <button class="lname" onclick={() => select(n)} ondblclick={() => drill(n)}>
                <Icon name={icon(n)} size={16} />
                <span class="text">{n.name}</span>
                {#if n.kind === 'dir'}
                  <span class="bar"><span style:width="{(n.size / parentSize) * 100}%"></span></span>
                {/if}
              </button>
              <TierBadge tier={n.tier} compact />
              <span class="faint num">{formatDate(n.modified)}</span>
              <span class="r num size">{n.kind === 'link' ? 'link' : formatBytes(n.size)}</span>
            </div>
          {/snippet}
        </VirtualList>
      </div>
      {#if data.moreCount > 0}
        <p class="more faint num">+ {data.moreCount.toLocaleString()} smaller items ({formatBytes(data.moreBytes)})</p>
      {/if}
    </div>
  {/if}
</div>

<style>
  .explorer {
    height: 100%;
    display: grid;
    grid-template-rows: auto minmax(180px, 44%) auto minmax(0, 1fr);
    gap: 10px;
    padding: 20px 32px 16px;
  }
  .explorer > * {
    min-width: 0;
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 16px;
    min-width: 0;
  }
  .crumbs {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
  }
  .up {
    width: 30px;
    padding: 0;
  }
  ol {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 2px;
    min-width: 0;
  }
  ol li {
    display: flex;
    align-items: center;
    color: var(--text-3);
  }
  ol button {
    border: none;
    background: none;
    padding: 4px 6px;
    border-radius: 6px;
    color: var(--text-2);
    cursor: pointer;
    font-weight: 560;
  }
  ol button:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  ol button.current {
    color: var(--text);
    font-weight: 680;
    font-size: 16px;
  }
  .here {
    display: flex;
    gap: 10px;
    align-items: center;
  }
  .here strong {
    font-family: var(--font-display);
    font-size: 20px;
  }
  .map {
    padding: 6px;
    min-height: 0;
  }
  .legend {
    list-style: none;
    margin: 0;
    padding: 0 2px;
    display: flex;
    gap: 16px;
    font-size: 12px;
    color: var(--text-2);
  }
  .legend li {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .sw {
    width: 10px;
    height: 10px;
    border-radius: 3px;
  }
  .list {
    display: flex;
    flex-direction: column;
    min-height: 0;
    overflow: hidden;
  }
  .lhead,
  .lrow {
    display: grid;
    grid-template-columns: 18px minmax(0, 1fr) 100px 110px 90px;
    gap: 14px;
    align-items: center;
    padding: 0 16px;
  }
  .lhead {
    height: 34px;
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-3);
    font-weight: 650;
    border-bottom: 1px solid var(--border);
    background: var(--surface-2);
  }
  .lbody {
    flex: 1;
    min-height: 0;
  }
  .lrow {
    width: 100%;
    border-bottom: 1px solid var(--border);
  }
  .lrow:hover {
    background: var(--surface-2);
  }
  .lrow.active {
    background: var(--accent-soft);
  }
  .lname {
    display: flex;
    align-items: center;
    gap: 9px;
    min-width: 0;
    height: 100%;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
  }
  .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-weight: 540;
  }
  .bar {
    flex: none;
    width: 70px;
    height: 5px;
    border-radius: 3px;
    background: var(--surface-3);
    overflow: hidden;
    margin-left: auto;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
  }
  .r {
    text-align: right;
  }
  .size {
    font-weight: 620;
  }
  .more {
    padding: 8px 16px;
    font-size: 12.5px;
    border-top: 1px solid var(--border);
  }
</style>
