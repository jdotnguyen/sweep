<script lang="ts">
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import UsageBar from '../components/UsageBar.svelte';
  import ViewHeader from '../components/ViewHeader.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes, formatCount } from '../format';
  import { TIERS } from '../tiers';
  import type { Overview } from '../types';

  let data = $state<Overview | null>(null);

  onMount(async () => {
    data = await api.getOverview();
  });

  const reclaimTotal = $derived(data ? data.reclaimable.safe + data.reclaimable.safeStar + data.reclaimable.caution : 0);
  const tiles = $derived(
    data
      ? [
          { tier: 'SAFE' as const, bytes: data.reclaimable.safe },
          { tier: 'SAFE*' as const, bytes: data.reclaimable.safeStar },
          { tier: 'CAUTION' as const, bytes: data.reclaimable.caution },
        ]
      : [],
  );
  // Wait briefly before opening details so a double-click (open in
  // Explorer) is not split by the panel narrowing the list.
  let pending: ReturnType<typeof setTimeout> | undefined;
  function select(id: number) {
    clearTimeout(pending);
    pending = setTimeout(() => app.inspect(id), 220);
  }
  function drill(id: number) {
    clearTimeout(pending);
    app.explore(id);
  }
  $effect(() => () => clearTimeout(pending));

  const maxFolder = $derived(data ? Math.max(1, ...data.topFolders.map((f) => f.size)) : 1);
</script>

<ViewHeader title="Overview" subtitle="Where your space went, and how much Sweep can help you get back." />

{#if data}
  <div class="grid">
    {#if data.drive}
      {@const d = data.drive}
      <section class="card drive">
        <div class="drive-head">
          <div>
            <h2>{d.label || 'Local Disk'} ({d.root.replace('\\', '')})</h2>
            <p class="muted num">
              {formatBytes(d.totalBytes - d.freeBytes)} used · {formatBytes(d.freeBytes)} free of {formatBytes(d.totalBytes)}
            </p>
          </div>
          <div class="free">
            <span class="faint">Could be free</span>
            <strong class="num">{formatBytes(d.freeBytes + reclaimTotal)}</strong>
          </div>
        </div>
        <UsageBar
          total={d.totalBytes}
          free={d.freeBytes}
          height={14}
          segments={tiles.map((t) => ({ label: TIERS[t.tier].label, bytes: t.bytes, color: TIERS[t.tier].color }))}
        />
        <ul class="legend">
          <li><span class="sw used"></span>Used</li>
          {#each tiles as t (t.tier)}
            <li><span class="sw" style:background={TIERS[t.tier].color}></span>Reclaimable · {TIERS[t.tier].label}</li>
          {/each}
          <li><span class="sw freesw"></span>Free</li>
        </ul>
      </section>
    {/if}

    <section class="tiles" aria-label="Reclaimable space">
      {#each tiles as t (t.tier)}
        <button class="card tile" onclick={() => app.show('cleanup')} style:--c={TIERS[t.tier].color}>
          <TierBadge tier={t.tier} />
          <span class="big num" data-testid="reclaim-{t.tier}">{formatBytes(t.bytes)}</span>
          <span class="muted small">{TIERS[t.tier].description}</span>
        </button>
      {/each}
    </section>

    <section class="card cta">
      <div>
        <h2>{formatBytes(reclaimTotal)} Sweep recognizes as removable</h2>
        <p class="muted">Review each item, see what it is, and pick what goes. Nothing is selected for you.</p>
      </div>
      <button class="btn primary large" onclick={() => app.show('cleanup')}>
        <Icon name="sparkle" size={17} /> Open Smart Cleanup
      </button>
    </section>

    <section class="card folders">
      <div class="section-head">
        <h2>Biggest folders</h2>
        <button class="btn ghost small" onclick={() => app.explore(0)}>Open Explorer <Icon name="chevron-right" size={14} /></button>
      </div>
      <ul>
        {#each data.topFolders as f (f.id)}
          <li>
            <button class="folder" onclick={() => select(f.id)} ondblclick={() => drill(f.id)}>
              <span class="fname"><Icon name={f.kind === 'file' ? 'file' : 'folder'} size={16} />{f.name}</span>
              <span class="track"><span class="fill" style:width="{(f.size / maxFolder) * 100}%"></span></span>
              <span class="fsize num">{formatBytes(f.size)}</span>
              <TierBadge tier={f.tier} compact />
            </button>
          </li>
        {/each}
      </ul>
    </section>

    <section class="notes faint">
      <span><Icon name="clock" size={14} /> Scanned {formatCount(data.root.files)} files in {(data.elapsedMs / 1000).toFixed(1)}s</span>
      {#if data.inaccessible > 0}
        <span><Icon name="lock" size={14} /> {formatCount(data.inaccessible)} folders couldn't be read without administrator rights, so their size isn't counted</span>
      {/if}
      {#if data.partial}
        <span class="warn"><Icon name="alert" size={14} /> Partial scan — you stopped it early, so totals are incomplete</span>
      {/if}
    </section>
  </div>
{/if}

<style>
  .grid {
    display: grid;
    gap: 16px;
    padding: 0 32px 32px;
    grid-template-columns: repeat(3, minmax(0, 1fr));
  }
  .drive,
  .cta,
  .folders,
  .notes {
    grid-column: 1 / -1;
  }
  .drive {
    padding: 20px 22px;
    display: grid;
    gap: 14px;
  }
  .drive-head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
  }
  .free {
    display: grid;
    text-align: right;
    font-size: 12px;
  }
  .free strong {
    font-family: var(--font-display);
    font-size: 22px;
    color: var(--text);
  }
  .legend {
    list-style: none;
    padding: 0;
    margin: 0;
    display: flex;
    flex-wrap: wrap;
    gap: 6px 18px;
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
  .sw.used {
    background: color-mix(in srgb, var(--text-2) 55%, var(--surface-3));
  }
  .sw.freesw {
    background: var(--surface-3);
    border: 1px solid var(--border-strong);
  }
  .tiles {
    display: contents;
  }
  .tile {
    display: grid;
    justify-items: start;
    gap: 8px;
    padding: 18px;
    text-align: left;
    cursor: pointer;
    border-top: 3px solid var(--c);
    transition: box-shadow 120ms, transform 120ms;
  }
  .tile:hover {
    box-shadow: var(--shadow);
    transform: translateY(-1px);
  }
  .big {
    font-family: var(--font-display);
    font-size: 28px;
    font-weight: 700;
  }
  .small {
    font-size: 12.5px;
  }
  .cta {
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 20px;
    padding: 20px 22px;
    background:
      linear-gradient(120deg, color-mix(in srgb, var(--accent) 10%, transparent), transparent 60%),
      var(--surface);
  }
  .cta p {
    margin-top: 4px;
  }
  .folders {
    padding: 18px 22px;
  }
  .section-head {
    display: flex;
    justify-content: space-between;
    align-items: center;
    margin-bottom: 8px;
  }
  .folders ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .folder {
    width: 100%;
    display: grid;
    grid-template-columns: minmax(160px, 240px) 1fr 80px 92px;
    gap: 14px;
    align-items: center;
    padding: 8px 6px;
    border: none;
    border-radius: 8px;
    background: none;
    text-align: left;
    cursor: pointer;
  }
  .folder:hover {
    background: var(--surface-2);
  }
  .fname {
    display: flex;
    gap: 8px;
    align-items: center;
    overflow: hidden;
    white-space: nowrap;
    text-overflow: ellipsis;
    font-weight: 560;
  }
  .track {
    height: 8px;
    border-radius: 4px;
    background: var(--surface-3);
    overflow: hidden;
  }
  .fill {
    display: block;
    height: 100%;
    background: var(--accent);
    border-radius: 0 4px 4px 0;
  }
  .fsize {
    text-align: right;
    font-weight: 600;
  }
  .notes {
    display: flex;
    flex-wrap: wrap;
    gap: 8px 22px;
    font-size: 12.5px;
  }
  .notes span {
    display: flex;
    gap: 6px;
    align-items: center;
  }
  .notes .warn {
    color: var(--warn-text);
  }
</style>
