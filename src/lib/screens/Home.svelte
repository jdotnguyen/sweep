<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import UsageBar from '../components/UsageBar.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes } from '../format';
  import type { Drive } from '../types';

  let drives: Drive[] = $state([]);
  let loaded = $state(false);

  onMount(async () => {
    drives = await api.listDrives();
    loaded = true;
  });

  async function pickFolder() {
    const folder = await api.pickFolder();
    if (folder) void app.startScan(folder);
  }
</script>

<div class="home">
  <header class="hero">
    <img src="/sweep.svg" alt="" width="56" height="56" />
    <h1>Find out what's filling your drive</h1>
    <p class="muted">
      Sweep scans your drive, explains what every big folder is, and only removes what you choose —
      after you review it.
    </p>
  </header>

  {#if app.scanError}
    <div class="error" role="alert"><Icon name="alert" size={16} /> {app.scanError}</div>
  {/if}

  <section class="drives" aria-label="Drives">
    {#each drives as drive (drive.root)}
      {@const used = drive.totalBytes - drive.freeBytes}
      <article class="drive card">
        <div class="top">
          <div class="icon"><Icon name="drive" size={22} /></div>
          <div class="name">
            <h2>{drive.label || 'Local Disk'} <span class="faint">({drive.root.replace('\\', '')})</span></h2>
            <p class="muted num">{formatBytes(drive.freeBytes)} free of {formatBytes(drive.totalBytes)}</p>
          </div>
        </div>
        <UsageBar total={drive.totalBytes} free={drive.freeBytes} height={8} />
        <div class="bottom">
          <span class="faint num">{Math.round((used / drive.totalBytes) * 100)}% used</span>
          <button class="btn primary" onclick={() => app.startScan(drive.root)}>
            Scan {drive.root.replace('\\', '')}
            <Icon name="arrow" size={16} />
          </button>
        </div>
      </article>
    {:else}
      {#if loaded}<p class="muted">No drives found.</p>{/if}
    {/each}
  </section>

  <button class="btn ghost folder" onclick={pickFolder}>
    <Icon name="folder-open" size={16} /> Scan a specific folder…
  </button>

  <ul class="promises">
    <li><Icon name="shield" size={16} /> Nothing is deleted without your review</li>
    <li><Icon name="trash" size={16} /> Goes to the Recycle Bin by default</li>
    <li><Icon name="lock" size={16} /> System files are never touched</li>
    <li><Icon name="info" size={16} /> No accounts, no tracking — works offline</li>
  </ul>
</div>

<style>
  .home {
    height: 100%;
    overflow: auto;
    display: flex;
    flex-direction: column;
    align-items: center;
    padding: 64px 32px 40px;
    gap: 28px;
    background:
      radial-gradient(900px 400px at 50% -10%, color-mix(in srgb, var(--accent) 12%, transparent), transparent),
      var(--bg);
  }
  .hero {
    display: grid;
    justify-items: center;
    gap: 12px;
    text-align: center;
    max-width: 560px;
  }
  .hero h1 {
    font-size: 30px;
  }
  .hero p {
    font-size: 15px;
  }
  .error {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 14px;
    border-radius: var(--radius);
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .drives {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(300px, 360px));
    gap: 16px;
    justify-content: center;
    width: 100%;
  }
  .drive {
    padding: 18px;
    display: grid;
    gap: 14px;
  }
  .top {
    display: flex;
    gap: 12px;
    align-items: center;
  }
  .icon {
    width: 42px;
    height: 42px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
  }
  .name h2 {
    font-size: 16px;
  }
  .bottom {
    display: flex;
    justify-content: space-between;
    align-items: center;
  }
  .folder {
    color: var(--text-2);
  }
  .promises {
    list-style: none;
    padding: 0;
    margin: 8px 0 0;
    display: flex;
    flex-wrap: wrap;
    justify-content: center;
    gap: 10px 24px;
    color: var(--text-2);
    font-size: 13px;
  }
  .promises li {
    display: flex;
    gap: 7px;
    align-items: center;
  }
</style>
