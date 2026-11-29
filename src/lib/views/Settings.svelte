<script lang="ts">
  import Icon from '../components/Icon.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import { api } from '../api';
  import { settings } from '../settings.svelte';

  let confirmClear = $state(false);
  let cleared = $state(false);

  async function clearHistory() {
    await api.historyClear();
    confirmClear = false;
    cleared = true;
  }
</script>

<ViewHeader title="Settings" />

<div class="body">
  <section class="card block">
    <h2>Cleaning</h2>
    <label class="row">
      <div>
        <span class="title">Delete permanently instead of using the Recycle Bin</span>
        <span class="muted small">
          Off by default. When on, cleaned items can't be restored, and the review screen asks you to press and hold to
          confirm.
        </span>
      </div>
      <input
        type="checkbox"
        role="switch"
        aria-label="Delete permanently"
        checked={settings.permanentDelete}
        onchange={(e) => settings.setPermanentDelete(e.currentTarget.checked)}
      />
    </label>
    {#if settings.permanentDelete}
      <p class="warn"><Icon name="alert" size={15} /> Permanent delete is on. Nothing Sweep removes will go to the Recycle Bin.</p>
    {/if}
  </section>

  <section class="card block">
    <h2>History</h2>
    <div class="row">
      <div>
        <span class="title">Clear history</span>
        <span class="muted small">Removes Sweep's record of past cleanups from this PC. It doesn't touch the Recycle Bin.</span>
      </div>
      {#if confirmClear}
        <div class="confirm">
          <button class="btn small" onclick={() => (confirmClear = false)}>Keep</button>
          <button class="btn small danger" onclick={clearHistory}>Clear all history</button>
        </div>
      {:else}
        <button class="btn" onclick={() => ((confirmClear = true), (cleared = false))}>Clear history…</button>
      {/if}
    </div>
    {#if cleared}<p class="ok" role="status"><Icon name="check" size={15} /> History cleared.</p>{/if}
  </section>

  <section class="card block about">
    <h2>About Sweep</h2>
    <p class="muted">Version 0.1.0 · MIT License</p>
    <ul>
      <li><Icon name="shield" size={15} /> No telemetry, no accounts. Sweep makes no network requests; the only web use is a search you click.</li>
      <li><Icon name="lock" size={15} /> System files are protected in code, not just by rules.</li>
      <li><Icon name="trash" size={15} /> Nothing is removed without the review screen.</li>
    </ul>
  </section>
</div>

<style>
  .body {
    padding: 0 32px 32px;
    display: grid;
    gap: 14px;
    max-width: 820px;
  }
  .block {
    padding: 18px 20px;
    display: grid;
    gap: 12px;
  }
  .block h2 {
    font-size: 15px;
  }
  .row {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 24px;
  }
  .row > div {
    display: grid;
    gap: 2px;
  }
  .title {
    font-weight: 600;
  }
  .small {
    font-size: 12.5px;
  }
  input[role='switch'] {
    width: 40px;
    height: 22px;
    border-radius: 999px;
    position: relative;
  }
  input[role='switch']::after {
    content: '';
    position: absolute;
    top: 2px;
    left: 2px;
    width: 15px;
    height: 15px;
    border: none;
    border-radius: 50%;
    background: var(--text-3);
    transform: none;
    transition: transform 140ms, background 140ms;
  }
  input[role='switch']:checked {
    background: var(--tier-danger);
    border-color: var(--tier-danger);
  }
  input[role='switch']:checked::after {
    background: #fff;
    transform: translateX(18px);
  }
  .warn,
  .ok {
    display: flex;
    gap: 8px;
    align-items: center;
    font-size: 13px;
    padding: 8px 12px;
    border-radius: 8px;
  }
  .warn {
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .ok {
    color: var(--tier-safe);
  }
  .confirm {
    display: flex;
    gap: 6px;
  }
  .about ul {
    margin: 0;
    padding: 0;
    list-style: none;
    display: grid;
    gap: 8px;
  }
  .about li {
    display: flex;
    gap: 8px;
    align-items: flex-start;
    font-size: 13.5px;
  }
</style>
