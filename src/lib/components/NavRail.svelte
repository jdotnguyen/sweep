<script lang="ts">
  import Icon from './Icon.svelte';
  import { app, type View } from '../state.svelte';
  import { formatBytes } from '../format';

  const items: { view: View; label: string; icon: string }[] = [
    { view: 'overview', label: 'Overview', icon: 'overview' },
    { view: 'cleanup', label: 'Smart Cleanup', icon: 'sparkle' },
    { view: 'explorer', label: 'Explorer', icon: 'grid' },
    { view: 'large', label: 'Large Files', icon: 'file' },
    { view: 'dev', label: 'Dev Junk', icon: 'code' },
    { view: 'history', label: 'History', icon: 'history' },
  ];
</script>

<nav class="rail" aria-label="Sections">
  <div class="brand">
    <img src="/sweep.svg" alt="" width="28" height="28" />
    <span>Sweep</span>
  </div>

  <div class="scan">
    <div class="target" title={app.summary?.root}>
      <Icon name="drive" size={16} />
      <span class="mono">{app.summary?.root ?? ''}</span>
    </div>
    <div class="meta faint">
      {app.summary ? `${formatBytes(app.summary.size)} scanned` : ''}
      {#if app.summary?.partial}<span class="partial">Partial scan</span>{/if}
    </div>
    <button class="btn small rescan" onclick={() => app.newScan()}>
      <Icon name="refresh" size={14} /> New scan
    </button>
  </div>

  <ul>
    {#each items as item (item.view)}
      <li>
        <button
          class="item"
          class:active={app.view === item.view}
          aria-current={app.view === item.view ? 'page' : undefined}
          onclick={() => app.show(item.view)}
        >
          <Icon name={item.icon} size={18} />
          {item.label}
        </button>
      </li>
    {/each}
  </ul>

  <div class="bottom">
    <button class="item" class:active={app.view === 'settings'} onclick={() => app.show('settings')}>
      <Icon name="settings" size={18} /> Settings
    </button>
    <p class="privacy faint">
      <Icon name="shield" size={14} /> Nothing leaves this PC.
    </p>
  </div>
</nav>

<style>
  .rail {
    display: flex;
    flex-direction: column;
    gap: 14px;
    padding: 16px 12px;
    background: var(--surface);
    border-right: 1px solid var(--border);
    min-height: 0;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 2px 8px 4px;
    font-family: var(--font-display);
    font-size: 19px;
    font-weight: 700;
    letter-spacing: -0.02em;
  }
  .scan {
    padding: 10px;
    border-radius: var(--radius);
    background: var(--surface-2);
    border: 1px solid var(--border);
    display: grid;
    gap: 6px;
  }
  .target {
    display: flex;
    align-items: center;
    gap: 8px;
    min-width: 0;
    font-weight: 600;
  }
  .target span {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    font-size: 13px;
  }
  .meta {
    font-size: 12px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .partial {
    color: var(--warn-text);
    background: var(--warn-soft);
    padding: 0 6px;
    border-radius: 4px;
    font-weight: 600;
  }
  .rescan {
    justify-self: start;
  }
  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 2px;
  }
  .item {
    width: 100%;
    display: flex;
    align-items: center;
    gap: 11px;
    height: 38px;
    padding: 0 10px;
    border: none;
    border-radius: 8px;
    background: transparent;
    color: var(--text-2);
    font-weight: 560;
    cursor: pointer;
    text-align: left;
  }
  .item:hover {
    background: var(--surface-3);
    color: var(--text);
  }
  .item.active {
    background: var(--accent-soft);
    color: var(--accent);
  }
  .bottom {
    margin-top: auto;
    display: grid;
    gap: 10px;
  }
  .privacy {
    display: flex;
    align-items: center;
    gap: 6px;
    font-size: 12px;
    padding: 0 10px;
  }
</style>
