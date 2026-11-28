<script lang="ts">
  // Progress while a confirmed plan runs, then the summary (spec: cleanup-execution).
  import Icon from '../components/Icon.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes } from '../format';
  import type { ItemStatus } from '../types';

  const p = $derived(app.cleanProgress);
  const done = $derived(app.cleanResult);
  let stopping = $state(false);

  const STATUS: Record<ItemStatus, { label: string; icon: string; cls: string }> = {
    removed: { label: 'Removed', icon: 'check', cls: 'ok' },
    partial: { label: 'Partly removed', icon: 'alert', cls: 'part' },
    skipped: { label: 'Skipped', icon: 'x', cls: 'skip' },
    notStarted: { label: 'Not started', icon: 'minus', cls: 'none' },
  };

  function stop() {
    stopping = true;
    void api.stopCleanup();
  }

  function toHistory() {
    app.finishClean();
    app.show('history');
  }

  function rescan() {
    app.finishClean();
    void app.startScan(app.summary?.root ?? 'C:\\');
  }
</script>

<div class="backdrop">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="clean-title">
    {#if !done}
      <div class="running" aria-live="polite">
        <h1 id="clean-title">Cleaning…</h1>
        <div class="bar" role="progressbar" aria-valuemin={0} aria-valuemax={p?.total ?? 1} aria-valuenow={p?.done ?? 0}>
          <span style:width="{p && p.total ? (p.done / p.total) * 100 : 0}%"></span>
        </div>
        <div class="row">
          <span class="num">{p?.done ?? 0} of {p?.total ?? '…'} items</span>
          <span class="num freed">{formatBytes(p?.freed ?? 0)} freed</span>
        </div>
        <p class="mono faint current" title={p?.current}>{p?.current ?? ''}</p>
        <button class="btn" onclick={stop} disabled={stopping}>
          {stopping ? 'Stopping after this item…' : 'Stop'}
        </button>
        <p class="faint small">Stopping leaves everything not yet started untouched.</p>
      </div>
    {:else}
      {@const o = done.outcome}
      <div class="done">
        <div class="hero" class:stopped={o.stopped}>
          <div class="check"><Icon name={o.stopped ? 'alert' : 'check'} size={30} stroke={2.4} /></div>
          <div>
            <h1 id="clean-title">{o.stopped ? 'Cleanup stopped' : 'Cleanup finished'}</h1>
            <p class="big num" data-testid="freed">{formatBytes(o.freed)} freed</p>
            <p class="muted">
              {o.destination === 'permanent' ? 'Deleted permanently.' : 'Moved to the Recycle Bin — you can restore anything from there.'}
            </p>
          </div>
        </div>

        <ul class="counts">
          <li><b class="num">{o.removed}</b> removed</li>
          {#if o.partial}<li><b class="num">{o.partial}</b> partly removed</li>{/if}
          {#if o.skipped}<li><b class="num">{o.skipped}</b> skipped</li>{/if}
          {#if o.notStarted}<li><b class="num" data-testid="not-started">{o.notStarted}</b> not started</li>{/if}
        </ul>

        <ul class="items">
          {#each o.items as r (r.path)}
            {@const s = STATUS[r.status.kind]}
            <li>
              <span class="st {s.cls}"><Icon name={s.icon} size={14} stroke={2.2} /> {s.label}</span>
              <span class="nm">
                <span class="name">{r.name}</span>
                <span class="mono faint path">{r.path}</span>
                {#if r.skips.length}
                  <span class="skips">
                    {#each r.skips.slice(0, 3) as k (k.path)}<span><span class="mono">{k.path.split('\\').pop()}</span> — {k.reason}</span>{/each}
                    {#if r.skippedCount > 3}<span class="faint">and {r.skippedCount - 3} more</span>{/if}
                  </span>
                {/if}
              </span>
              <span class="num fr">{formatBytes(r.freed)}</span>
            </li>
          {/each}
          {#each o.dropped as d (d.path)}
            <li>
              <span class="st skip"><Icon name="x" size={14} stroke={2.2} /> Skipped</span>
              <span class="nm"><span class="mono path">{d.path}</span><span class="skips"><span>{d.reason}</span></span></span>
              <span class="num fr">0 B</span>
            </li>
          {/each}
        </ul>

        <footer class="foot">
          {#if o.destination === 'recycleBin'}
            <button class="btn" onclick={() => api.openRecycleBin()}><Icon name="trash" size={15} /> Open Recycle Bin</button>
          {/if}
          {#if done.historyId}
            <button class="btn" onclick={toHistory}><Icon name="history" size={15} /> View in History</button>
          {/if}
          <span class="spacer"></span>
          <button class="btn" onclick={() => app.finishClean()}>Back to results</button>
          <button class="btn primary" onclick={rescan}><Icon name="refresh" size={15} /> Scan again</button>
        </footer>
      </div>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 60;
    display: grid;
    place-items: center;
    padding: 28px;
    background: rgb(10 12 18 / 50%);
    backdrop-filter: blur(3px);
  }
  .dialog {
    width: min(760px, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .running {
    padding: 32px;
    display: grid;
    gap: 14px;
    justify-items: center;
    text-align: center;
  }
  .bar {
    width: 100%;
    height: 10px;
    border-radius: 999px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    background: var(--accent);
    transition: width 200ms;
  }
  .row {
    width: 100%;
    display: flex;
    justify-content: space-between;
    color: var(--text-2);
  }
  .freed {
    font-weight: 650;
    color: var(--text);
  }
  .current {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-height: 20px;
  }
  .small {
    font-size: 12.5px;
  }
  .done {
    display: flex;
    flex-direction: column;
    min-height: 0;
  }
  .hero {
    display: flex;
    gap: 18px;
    align-items: center;
    padding: 26px 28px 16px;
  }
  .check {
    width: 60px;
    height: 60px;
    flex: none;
    border-radius: 50%;
    display: grid;
    place-items: center;
    background: color-mix(in srgb, var(--tier-safe) 18%, transparent);
    color: var(--tier-safe);
  }
  .stopped .check {
    background: var(--warn-soft);
    color: var(--warn-text);
  }
  .big {
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 750;
    margin: 2px 0;
  }
  .counts {
    list-style: none;
    margin: 0;
    padding: 0 28px 14px;
    display: flex;
    gap: 18px;
    color: var(--text-2);
  }
  .counts b {
    color: var(--text);
  }
  .items {
    list-style: none;
    margin: 0;
    padding: 6px 28px;
    overflow: auto;
    border-top: 1px solid var(--border);
    flex: 1;
    min-height: 0;
  }
  .items li {
    display: grid;
    grid-template-columns: 140px minmax(0, 1fr) 80px;
    gap: 12px;
    align-items: start;
    padding: 9px 0;
    border-bottom: 1px solid var(--border);
  }
  .st {
    display: inline-flex;
    gap: 5px;
    align-items: center;
    font-size: 12.5px;
    font-weight: 650;
  }
  .st.ok {
    color: var(--tier-safe);
  }
  .st.part {
    color: var(--warn-text);
  }
  .st.skip {
    color: var(--danger-text);
  }
  .st.none {
    color: var(--text-3);
  }
  .nm {
    display: grid;
    min-width: 0;
  }
  .name {
    font-weight: 600;
  }
  .path {
    font-size: 11.5px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .skips {
    display: grid;
    font-size: 12.5px;
    color: var(--text-2);
    margin-top: 3px;
  }
  .fr {
    text-align: right;
    font-weight: 620;
  }
  .foot {
    display: flex;
    gap: 8px;
    padding: 14px 28px;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }
  .spacer {
    flex: 1;
  }
</style>
