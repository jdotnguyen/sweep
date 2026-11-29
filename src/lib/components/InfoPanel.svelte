<script lang="ts">
  import Icon from './Icon.svelte';
  import TierBadge from './TierBadge.svelte';
  import { api } from '../api';
  import { app, UNKNOWN_SOURCES } from '../state.svelte';
  import { formatBytes, formatCount, formatDate } from '../format';
  import { NATIVE_TOOLS, TIERS, nativeTool } from '../tiers';
  import type { ItemInfo } from '../types';

  let { id }: { id: number } = $props();
  let info = $state<ItemInfo | null>(null);
  let copied = $state(false);

  $effect(() => {
    const want = id;
    void api.getInfo(want).then((i) => {
      if (want === id) info = i;
    });
  });

  const node = $derived(info?.node);
  const tool = $derived(nativeTool(info?.rule?.action));
  const selected = $derived(node ? app.selection.covers(node) : false);

  async function copy() {
    if (!node) return;
    await navigator.clipboard?.writeText(node.path);
    copied = true;
    setTimeout(() => (copied = false), 1200);
  }
</script>

<aside class="panel" aria-label="Item details">
  <header class="top">
    <span class="eyebrow faint">Details</span>
    <button class="btn ghost small close" aria-label="Close details" onclick={() => app.inspect(null)}><Icon name="x" size={16} /></button>
  </header>

  {#if info && node}
    <div class="scroll">
      <div class="title">
        <div class="ticon" style:--c={TIERS[node.tier].color}>
          <Icon name={node.kind === 'file' ? 'file' : node.kind === 'link' ? 'link' : 'folder'} size={20} />
        </div>
        <div class="tt">
          <h2>{info.rule && info.node.matchedHere ? info.rule.name : node.name}</h2>
          {#if info.rule && info.node.matchedHere && info.rule.name !== node.name}
            <p class="faint">{node.name}</p>
          {/if}
        </div>
      </div>

      <div class="tierline">
        <TierBadge tier={node.tier} />
        <span class="muted small">{TIERS[node.tier].description}</span>
      </div>

      <div class="path">
        <span class="mono">{node.path}</span>
        <button class="btn ghost small" aria-label="Copy path" onclick={copy}><Icon name={copied ? 'check' : 'copy'} size={14} /></button>
      </div>

      <dl class="facts">
        <div><dt>Size</dt><dd class="num">{node.kind === 'link' ? 'Link' : formatBytes(node.size)}</dd></div>
        <div><dt>Files</dt><dd class="num">{formatCount(node.files)}</dd></div>
        <div><dt>Last changed</dt><dd class="num">{formatDate(node.modified)}</dd></div>
      </dl>

      {#if node.kind === 'link'}
        <div class="callout">
          <Icon name="link" size={16} />
          <p>This is a link to another location. Sweep lists it but never follows it, so its target isn't counted or touched.</p>
        </div>
      {/if}

      {#if info.insideOf}
        <button class="inside" onclick={() => app.inspect(info!.insideOf!.id)}>
          <Icon name="folder" size={14} /> Part of <strong>{info.insideOf.name}</strong> — {info.rule?.name}
          <Icon name="chevron-right" size={14} />
        </button>
      {/if}

      {#if info.rule}
        <section class="facts-text">
          <h3>What it is</h3>
          <p>{info.rule.what}</p>
          <h3>Created by</h3>
          <p>{info.rule.creator}</p>
          <h3>If you remove it</h3>
          <p>{info.rule.ifRemoved}</p>
          <h3>How to get it back</h3>
          <p>{info.rule.restore}</p>
          {#if info.rule.contentsOnly && info.node.matchedHere}
            <p class="note faint"><Icon name="info" size={13} /> Sweep removes what's inside and keeps the folder itself, because programs expect it to exist.</p>
          {/if}
          {#if info.rule.needsAdmin}
            <p class="note faint"><Icon name="shield" size={13} /> Needs administrator permission. Windows will ask when you clean it.</p>
          {/if}
        </section>
      {:else if info.unknown}
        <section class="facts-text">
          <h3>Unknown — not in Sweep's rules</h3>
          <p>Sweep doesn't recognize this {node.kind === 'file' ? 'file' : 'folder'}, so it can't tell you whether it's safe to remove. Here's what it can see:</p>
          {#if info.unknown.ownerGuess}
            <p><span class="faint">Probably belongs to</span> <strong>{info.unknown.ownerGuess}</strong> <span class="faint">(a guess from where it sits)</span></p>
          {/if}
          <button class="btn small" onclick={() => api.openSearch(info!.unknown!.searchQuery)}>
            <Icon name="search" size={14} /> Search the web for this {node.kind === 'file' ? 'file' : 'folder'}
          </button>
          <p class="note faint">Opens your browser with: <span class="mono">{info.unknown.searchQuery}</span></p>
        </section>
      {/if}

      {#if node.tier === 'DANGER'}
        <div class="callout danger">
          <Icon name="lock" size={16} />
          <p><strong>Protected.</strong> Sweep never deletes this.{tool ? ' Use the Windows tool below instead.' : ''}</p>
        </div>
      {/if}

      {#if tool}
        <section class="tool">
          <h3><Icon name="tool" size={15} /> The right way to clean this</h3>
          <p class="muted">{NATIVE_TOOLS[tool]?.description}</p>
          <button class="btn" onclick={() => (app.nativeRequest = { tool, node: node! })}>
            {NATIVE_TOOLS[tool]?.label}
          </button>
        </section>
      {/if}

      {#if info.rule?.sources.length}
        <section class="sources">
          <h3>Sources</h3>
          <ul>
            {#each info.rule.sources as s (s)}<li class="faint">{s}</li>{/each}
          </ul>
        </section>
      {/if}
    </div>

    <footer class="actions">
      <button class="btn" onclick={() => api.reveal(node!.path)}><Icon name="external" size={15} /> Show in File Explorer</button>
      {#if node.deletable && node.tier === 'UNKNOWN' && !UNKNOWN_SOURCES.includes(app.view)}
        <span class="faint hint">Unknown items can be selected from Explorer or Large Files.</span>
      {:else if node.deletable}
        {#if selected}
          <button class="btn" onclick={() => app.selection.remove(node!.id)} disabled={!app.selection.has(node.id)}>
            <Icon name="minus" size={15} /> {app.selection.has(node.id) ? 'Remove from cleanup' : 'In cleanup'}
          </button>
        {:else}
          <button class="btn primary" onclick={() => app.selection.add(node!, app.view)}><Icon name="plus" size={15} /> Add to cleanup</button>
        {/if}
      {/if}
    </footer>
  {/if}
</aside>

<style>
  .panel {
    display: flex;
    flex-direction: column;
    min-height: 0;
    background: var(--surface);
    border-left: 1px solid var(--border);
    animation: slide 160ms ease-out;
  }
  @keyframes slide {
    from {
      transform: translateX(16px);
      opacity: 0;
    }
  }
  .top {
    display: flex;
    justify-content: space-between;
    align-items: center;
    padding: 12px 14px 0 20px;
  }
  .eyebrow {
    font-size: 11.5px;
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-weight: 650;
  }
  .close {
    width: 30px;
    padding: 0;
  }
  .scroll {
    flex: 1;
    overflow: auto;
    padding: 10px 20px 20px;
    display: grid;
    gap: 16px;
    align-content: start;
  }
  .title {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .ticon {
    width: 42px;
    height: 42px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--c) 16%, transparent);
    color: var(--text);
    flex: none;
  }
  .tt {
    min-width: 0;
  }
  .tt h2 {
    font-size: 17px;
    overflow-wrap: anywhere;
  }
  .tt p {
    font-size: 12.5px;
  }
  .tierline {
    display: grid;
    gap: 6px;
    justify-items: start;
  }
  .small {
    font-size: 12.5px;
  }
  .path {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--surface-2);
    border: 1px solid var(--border);
  }
  .path .mono {
    flex: 1;
    overflow-wrap: anywhere;
    font-size: 12px;
    padding-top: 4px;
  }
  .path .btn {
    width: 28px;
    padding: 0;
  }
  .facts {
    display: grid;
    grid-template-columns: repeat(3, 1fr);
    gap: 8px;
    margin: 0;
  }
  .facts div {
    padding: 8px 10px;
    border-radius: 8px;
    background: var(--surface-2);
  }
  dt {
    font-size: 11px;
    color: var(--text-3);
    text-transform: uppercase;
    letter-spacing: 0.05em;
    font-weight: 650;
  }
  dd {
    margin: 2px 0 0;
    font-weight: 650;
  }
  .inside {
    display: flex;
    align-items: center;
    gap: 6px;
    border: 1px dashed var(--border-strong);
    border-radius: 8px;
    background: none;
    padding: 8px 10px;
    font-size: 13px;
    cursor: pointer;
    text-align: left;
    color: var(--text-2);
  }
  .inside:hover {
    color: var(--text);
    border-color: var(--accent);
  }
  .facts-text {
    display: grid;
    gap: 4px;
  }
  .facts-text h3 {
    margin-top: 8px;
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-3);
  }
  .facts-text h3:first-child {
    margin-top: 0;
  }
  .facts-text .btn {
    justify-self: start;
    margin-top: 8px;
  }
  .note {
    display: flex;
    gap: 6px;
    align-items: flex-start;
    font-size: 12.5px;
    margin-top: 6px;
  }
  .note .mono {
    font-size: 11.5px;
  }
  .callout {
    display: flex;
    gap: 10px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-2);
    font-size: 13px;
  }
  .callout.danger {
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .tool {
    display: grid;
    gap: 8px;
    padding: 12px;
    border-radius: 10px;
    border: 1px solid var(--border);
    background: var(--surface-2);
  }
  .tool h3 {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .tool .btn {
    justify-self: start;
  }
  .sources h3 {
    font-size: 12px;
    text-transform: uppercase;
    letter-spacing: 0.05em;
    color: var(--text-3);
  }
  .sources ul {
    margin: 4px 0 0;
    padding-left: 18px;
    font-size: 12.5px;
  }
  .hint {
    font-size: 12.5px;
    align-self: center;
  }
  .actions {
    display: flex;
    gap: 8px;
    padding: 12px 20px;
    border-top: 1px solid var(--border);
    flex-wrap: wrap;
  }
</style>
