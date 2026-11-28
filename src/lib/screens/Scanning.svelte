<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import { app } from '../state.svelte';
  import { formatBytes, formatCount } from '../format';

  const p = $derived(app.progress);
  let cancelling = $state(false);

  function elapsed(ms: number): string {
    const s = Math.floor(ms / 1000);
    return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${s % 60}s`;
  }

  function cancel() {
    cancelling = true;
    app.cancelScan();
  }
</script>

<div class="scanning" aria-live="polite">
  <div class="orb" aria-hidden="true">
    <div class="ring"></div>
    <div class="ring two"></div>
    <img src="/sweep.svg" alt="" width="64" height="64" />
  </div>

  <h1>Scanning <span class="mono target">{app.scanTarget}</span></h1>

  <dl class="stats">
    <div>
      <dt>Found</dt>
      <dd class="num" data-testid="scan-bytes">{formatBytes(p?.bytes ?? 0)}</dd>
    </div>
    <div>
      <dt>Items</dt>
      <dd class="num">{formatCount(p?.items ?? 0)}</dd>
    </div>
    <div>
      <dt>Elapsed</dt>
      <dd class="num">{elapsed(p?.elapsedMs ?? 0)}</dd>
    </div>
  </dl>

  <p class="current mono faint" title={p?.current}>{p?.current ?? 'Starting…'}</p>

  {#if (p?.inaccessible ?? 0) > 0}
    <p class="faint small">
      <Icon name="lock" size={13} /> {formatCount(p!.inaccessible)} folders need administrator access and are skipped
    </p>
  {/if}

  <button class="btn" onclick={cancel} disabled={cancelling}>
    {cancelling ? 'Stopping…' : 'Cancel — keep what was found'}
  </button>
</div>

<style>
  .scanning {
    height: 100%;
    display: flex;
    flex-direction: column;
    align-items: center;
    justify-content: center;
    gap: 22px;
    padding: 32px;
    background:
      radial-gradient(700px 360px at 50% 30%, color-mix(in srgb, var(--accent) 10%, transparent), transparent),
      var(--bg);
  }
  .orb {
    position: relative;
    width: 150px;
    height: 150px;
    display: grid;
    place-items: center;
  }
  .ring {
    position: absolute;
    inset: 0;
    border-radius: 50%;
    border: 3px solid transparent;
    border-top-color: var(--accent);
    border-right-color: color-mix(in srgb, var(--accent) 40%, transparent);
    animation: spin 1.4s linear infinite;
  }
  .ring.two {
    inset: 14px;
    border-top-color: var(--tier-safe);
    border-right-color: transparent;
    border-left-color: color-mix(in srgb, var(--tier-safe) 40%, transparent);
    animation-duration: 2.2s;
    animation-direction: reverse;
  }
  @keyframes spin {
    to {
      transform: rotate(360deg);
    }
  }
  h1 {
    font-size: 22px;
    text-align: center;
  }
  .target {
    font-size: 18px;
    color: var(--text-2);
  }
  .stats {
    display: flex;
    gap: 40px;
    margin: 0;
  }
  .stats div {
    text-align: center;
  }
  dt {
    font-size: 12px;
    color: var(--text-3);
    text-transform: uppercase;
    letter-spacing: 0.06em;
    font-weight: 600;
  }
  dd {
    margin: 4px 0 0;
    font-family: var(--font-display);
    font-size: 30px;
    font-weight: 650;
  }
  .current {
    max-width: 640px;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    min-height: 20px;
  }
  .small {
    font-size: 12.5px;
    display: flex;
    gap: 6px;
    align-items: center;
  }
</style>
