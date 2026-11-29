<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import VirtualList from '../components/VirtualList.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes, formatDate } from '../format';
  import type { FileType, LargeFile } from '../types';

  const MB = 1024 * 1024;
  const sizes = [
    { label: '1 MB', value: MB },
    { label: '100 MB', value: 100 * MB },
    { label: '500 MB', value: 500 * MB },
    { label: '1 GB', value: 1024 * MB },
    { label: '5 GB', value: 5 * 1024 * MB },
  ];
  const types: { value: FileType | null; label: string; icon: string }[] = [
    { value: null, label: 'All', icon: 'file' },
    { value: 'video', label: 'Videos', icon: 'film' },
    { value: 'disk-image', label: 'Disk images', icon: 'disc' },
    { value: 'archive', label: 'Archives', icon: 'archive' },
    { value: 'installer', label: 'Installers', icon: 'package' },
    { value: 'image', label: 'Images', icon: 'image' },
    { value: 'audio', label: 'Audio', icon: 'music' },
    { value: 'document', label: 'Documents', icon: 'doc' },
    { value: 'data', label: 'Data', icon: 'database' },
    { value: 'other', label: 'Other', icon: 'file' },
  ];
  const typeIcon = Object.fromEntries(types.map((t) => [t.value ?? 'all', t.icon]));

  let minSize = $state(100 * MB);
  let fileType = $state<FileType | null>(null);
  let files: LargeFile[] = $state([]);
  let loaded = $state(false);

  $effect(() => {
    const min = minSize;
    const type = fileType;
    void api.getLargeFiles(min, type).then((f) => {
      if (min === minSize && type === fileType) {
        files = f;
        loaded = true;
      }
    });
  });

  const total = $derived(files.reduce((s, f) => s + f.size, 0));

  function folderOf(path: string): string {
    const dir = path.slice(0, path.lastIndexOf('\\')) || path;
    return dir.endsWith(':') ? dir + '\\' : dir;
  }
</script>

<div class="page">
  <ViewHeader title="Large Files" subtitle="The biggest single files in this scan. Old videos, disk images and installers are common finds." />

  <div class="filters">
    <label class="size">
      <span class="faint">At least</span>
      <select bind:value={minSize} aria-label="Minimum size">
        {#each sizes as s (s.value)}<option value={s.value}>{s.label}</option>{/each}
      </select>
    </label>
    <div class="chips" role="group" aria-label="File type">
      {#each types as t (t.label)}
        <button class="chip" class:on={fileType === t.value} aria-pressed={fileType === t.value} onclick={() => (fileType = t.value)}>
          <Icon name={t.icon} size={14} /> {t.label}
        </button>
      {/each}
    </div>
    <span class="count faint num" data-testid="large-count">{files.length.toLocaleString()} files · {formatBytes(total)}</span>
  </div>

  <div class="list card">
    <div class="lhead"><span></span><span>Name</span><span>Safety</span><span>Modified</span><span class="r">Size</span></div>
    <div class="lbody">
      {#if loaded && files.length === 0}
        <p class="none muted">No files this big{fileType ? ' of this type' : ''}.</p>
      {:else}
        <VirtualList items={files} rowHeight={52} label="Large files">
          {#snippet row(f: LargeFile)}
            <div class="lrow" class:active={app.infoId === f.id}>
              <input
                type="checkbox"
                aria-label="Select {f.name}"
                checked={app.selection.covers(f)}
                disabled={!f.deletable}
                onchange={() => app.selection.toggle(f, 'large')}
              />
              <button class="lname" onclick={() => app.inspect(f.id)}>
                <span class="ficon"><Icon name={typeIcon[f.fileType] ?? 'file'} size={17} /></span>
                <span class="texts">
                  <span class="text">{f.name}</span>
                  <span class="where mono faint" title={f.path}>{folderOf(f.path)}</span>
                </span>
              </button>
              <TierBadge tier={f.tier} compact />
              <span class="faint num">{formatDate(f.modified)}</span>
              <span class="r num sz">{formatBytes(f.size)}</span>
            </div>
          {/snippet}
        </VirtualList>
      {/if}
    </div>
  </div>
</div>

<style>
  .page {
    height: 100%;
    display: flex;
    flex-direction: column;
  }
  .filters {
    display: flex;
    align-items: center;
    gap: 16px;
    padding: 0 32px 14px;
    flex-wrap: wrap;
  }
  .size {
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
  .chips {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
  }
  .chip {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 30px;
    padding: 0 11px;
    border-radius: 999px;
    border: 1px solid var(--border);
    background: var(--surface);
    color: var(--text-2);
    cursor: pointer;
    font-size: 13px;
    font-weight: 540;
  }
  .chip:hover {
    border-color: var(--border-strong);
    color: var(--text);
  }
  .chip.on {
    background: var(--accent-soft);
    border-color: color-mix(in srgb, var(--accent) 40%, transparent);
    color: var(--accent);
  }
  .count {
    margin-left: auto;
    font-size: 13px;
  }
  .list {
    flex: 1;
    min-height: 0;
    margin: 0 32px 16px;
    display: flex;
    flex-direction: column;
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
    gap: 12px;
    min-width: 0;
    height: 100%;
    border: none;
    background: none;
    padding: 0;
    text-align: left;
    cursor: pointer;
  }
  .ficon {
    width: 32px;
    height: 32px;
    border-radius: 8px;
    background: var(--surface-3);
    color: var(--text-2);
    display: grid;
    place-items: center;
    flex: none;
  }
  .texts {
    display: grid;
    min-width: 0;
  }
  .text,
  .where {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .text {
    font-weight: 560;
  }
  .where {
    font-size: 11.5px;
  }
  .r {
    text-align: right;
  }
  .sz {
    font-weight: 650;
  }
  .none {
    padding: 24px;
  }
</style>
