<script lang="ts">
  import Home from './lib/screens/Home.svelte';
  import Scanning from './lib/screens/Scanning.svelte';
  import NavRail from './lib/components/NavRail.svelte';
  import SelectionBar from './lib/components/SelectionBar.svelte';
  import InfoPanel from './lib/components/InfoPanel.svelte';
  import Overview from './lib/views/Overview.svelte';
  import SmartCleanup from './lib/views/SmartCleanup.svelte';
  import Explorer from './lib/views/Explorer.svelte';
  import LargeFiles from './lib/views/LargeFiles.svelte';
  import DevJunk from './lib/views/DevJunk.svelte';
  import History from './lib/views/History.svelte';
  import Settings from './lib/views/Settings.svelte';
  import Review from './lib/screens/Review.svelte';
  import Cleaning from './lib/screens/Cleaning.svelte';
  import NativeTool from './lib/screens/NativeTool.svelte';
  import Icon from './lib/components/Icon.svelte';
  import { app } from './lib/state.svelte';
</script>

{#if app.phase === 'home'}
  <Home />
{:else if app.phase === 'scanning'}
  <Scanning />
{:else}
  <div class="shell" class:with-panel={app.infoId !== null}>
    <NavRail />
    <main class="main">
      {#if app.stale}
        <div class="stale" role="status">
          <Icon name="info" size={15} /> These results are from before your last cleanup.
          <button class="btn small" onclick={() => app.startScan(app.summary?.root ?? 'C:\\')}>Scan again</button>
        </div>
      {/if}
      <div class="view" data-view={app.view}>
        {#key app.generation}
          {#if app.view === 'overview'}
            <Overview />
          {:else if app.view === 'cleanup'}
            <SmartCleanup />
          {:else if app.view === 'explorer'}
            <Explorer />
          {:else if app.view === 'large'}
            <LargeFiles />
          {:else if app.view === 'dev'}
            <DevJunk />
          {:else if app.view === 'history'}
            <History />
          {:else}
            <Settings />
          {/if}
        {/key}
      </div>
      <SelectionBar />
    </main>
    {#if app.infoId !== null}
      <InfoPanel id={app.infoId} />
    {/if}
  </div>
{/if}

{#if app.reviewing}
  <Review />
{/if}
{#if app.cleaning !== 'idle'}
  <Cleaning />
{/if}
{#if app.nativeRequest}
  <NativeTool />
{/if}

<style>
  .shell {
    display: grid;
    grid-template-columns: var(--rail) minmax(0, 1fr);
    height: 100%;
  }
  .shell.with-panel {
    grid-template-columns: var(--rail) minmax(0, 1fr) var(--panel);
  }
  .main {
    display: flex;
    flex-direction: column;
    min-width: 0;
    min-height: 0;
  }
  .stale {
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 8px 32px;
    font-size: 13px;
    background: var(--warn-soft);
    color: var(--warn-text);
  }
  .stale .btn {
    margin-left: auto;
  }
  .view {
    flex: 1;
    min-height: 0;
    overflow: auto;
  }
</style>
