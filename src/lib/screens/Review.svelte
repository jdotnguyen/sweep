<script lang="ts">
  // The mandatory review step (spec: cleanup-review). Nothing is removed
  // without passing through here, and the core refuses plans that did not.
  import { onMount } from 'svelte';
  import { SvelteSet } from 'svelte/reactivity';
  import Icon from '../components/Icon.svelte';
  import TierBadge from '../components/TierBadge.svelte';
  import HoldButton from '../components/HoldButton.svelte';
  import { api } from '../api';
  import { app } from '../state.svelte';
  import { settings } from '../settings.svelte';
  import { formatBytes } from '../format';
  import { TIERS } from '../tiers';
  import type { Plan, PlanItem } from '../types';

  let plan = $state<Plan | null>(null);
  let error = $state<string | null>(null);
  let busy = $state(false);
  const acks = new SvelteSet<number>();

  async function load() {
    plan = await api.createPlan(app.selection.ids(), settings.permanentDelete);
    for (const id of [...acks]) if (!plan.items.some((i) => i.id === id)) acks.delete(id);
  }

  onMount(load);

  const groups = $derived(
    plan
      ? (['SAFE', 'SAFE*', 'CAUTION'] as const)
          .map((tier) => ({ tier, items: plan!.items.filter((i) => i.tier === tier) }))
          .filter((g) => g.items.length)
      : [],
  );
  const needAck = $derived(plan ? plan.items.filter((i) => i.tier === 'CAUTION' && !acks.has(i.id)).length : 0);
  const bypassing = $derived(plan ? plan.items.filter((i) => i.bypassesBin) : []);
  const permanent = $derived(plan ? plan.destination === 'permanent' || bypassing.length > 0 : false);
  const admin = $derived(plan ? plan.items.filter((i) => i.needsAdmin).length : 0);

  async function removeItem(item: PlanItem) {
    app.selection.remove(item.id);
    acks.delete(item.id);
    if (app.selection.count === 0) {
      cancel();
      return;
    }
    await load();
  }

  function cancel() {
    void api.discardPlan();
    app.reviewing = false;
  }

  async function confirm() {
    if (!plan || needAck > 0 || busy) return;
    busy = true;
    error = null;
    await app.listenClean();
    app.beginClean();
    try {
      await api.executePlan(plan.token, [...acks], permanent);
    } catch (e) {
      app.finishClean();
      app.reviewing = true;
      error = String(e);
      await load();
    } finally {
      busy = false;
    }
  }

  function onkeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') cancel();
  }
</script>

<svelte:window {onkeydown} />

<div class="backdrop">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="review-title">
    <header class="head">
      <div>
        <h1 id="review-title">Review before cleaning</h1>
        <p class="muted">Nothing has been removed yet. Check each item, then confirm.</p>
      </div>
      <button class="btn ghost small close" aria-label="Cancel review" onclick={cancel}><Icon name="x" size={18} /></button>
    </header>

    {#if plan}
      <div class="summary">
        <div class="stat">
          <span class="faint">Items</span><strong class="num">{plan.items.length}</strong>
        </div>
        <div class="stat">
          <span class="faint">Total</span><strong class="num" data-testid="review-total">{formatBytes(plan.total)}</strong>
        </div>
        <div class="stat dest" class:perm={plan.destination === 'permanent'}>
          <span class="faint">Destination</span>
          <strong data-testid="review-destination">
            <Icon name={plan.destination === 'permanent' ? 'alert' : 'trash'} size={16} />
            {plan.destination === 'permanent' ? 'Deleted permanently' : 'Recycle Bin'}
          </strong>
        </div>
      </div>

      <div class="body">
        {#if plan.destination === 'permanent'}
          <div class="callout danger" role="alert">
            <Icon name="alert" size={18} />
            <p><strong>These items cannot be restored.</strong> Permanent delete is on in Settings, so nothing goes to the Recycle Bin.</p>
          </div>
        {:else if bypassing.length}
          <div class="callout danger" role="alert">
            <Icon name="alert" size={18} />
            <p>
              <strong>{bypassing.length === 1 ? '1 item is' : `${bypassing.length} items are`} too big for the Recycle Bin</strong> on
              {bypassing.length === 1 ? 'its' : 'their'} drive, so Windows would delete {bypassing.length === 1 ? 'it' : 'them'} permanently.
              {bypassing.length === 1 ? 'It is' : 'They are'} marked below.
            </p>
          </div>
        {/if}

        {#if admin > 0}
          <div class="callout">
            <Icon name="shield" size={18} />
            <p>{admin === 1 ? '1 item needs' : `${admin} items need`} administrator permission. Windows will ask once, just for {admin === 1 ? 'it' : 'those'}.</p>
          </div>
        {/if}

        {#if plan.dropped.length}
          <div class="callout">
            <Icon name="info" size={18} />
            <div>
              <p>Left out of this cleanup:</p>
              <ul class="dropped">
                {#each plan.dropped as d (d.path)}<li><span class="mono">{d.path}</span> — {d.reason}</li>{/each}
              </ul>
            </div>
          </div>
        {/if}

        {#each groups as g (g.tier)}
          <section class="group" style:--c={TIERS[g.tier].color}>
            <h2>
              <TierBadge tier={g.tier} />
              <span class="gsum faint num">{g.items.length} {g.items.length === 1 ? 'item' : 'items'} · {formatBytes(g.items.reduce((s, i) => s + i.size, 0))}</span>
            </h2>
            <ul>
              {#each g.items as item (item.id)}
                <li class="item" class:caution={g.tier === 'CAUTION'} data-testid="review-item">
                  <div class="line">
                    <div class="names">
                      <span class="name">{item.ruleName ?? item.name}</span>
                      <span class="mono faint path" title={item.path}>{item.path}{item.contentsOnly ? '\\*' : ''}</span>
                    </div>
                    {#if item.bypassesBin && plan.destination !== 'permanent'}
                      <span class="perm-tag"><Icon name="alert" size={13} /> Permanent</span>
                    {/if}
                    {#if item.needsAdmin}<span class="admin" title="Needs administrator permission"><Icon name="shield" size={14} /></span>{/if}
                    <span class="size num">{formatBytes(item.size)}</span>
                    <button class="btn ghost small rm" aria-label="Remove {item.ruleName ?? item.name} from this cleanup" onclick={() => removeItem(item)}>
                      <Icon name="x" size={15} />
                    </button>
                  </div>
                  {#if g.tier === 'CAUTION'}
                    <div class="warn">
                      {#if item.unknown}
                        <p><strong>Sweep does not recognize this item.</strong> It can't tell you what it is or whether anything needs it.</p>
                      {:else}
                        <p><strong>If you remove it:</strong> {item.ifRemoved}</p>
                        {#if item.restore}<p><strong>To get it back:</strong> {item.restore}</p>{/if}
                      {/if}
                      <label class="ack">
                        <input
                          type="checkbox"
                          checked={acks.has(item.id)}
                          onchange={(e) => (e.currentTarget.checked ? acks.add(item.id) : acks.delete(item.id))}
                        />
                        I understand
                      </label>
                    </div>
                  {/if}
                </li>
              {/each}
            </ul>
          </section>
        {/each}
      </div>

      <footer class="foot">
        {#if error}<p class="err" role="alert"><Icon name="alert" size={15} /> {error}</p>{/if}
        <button class="btn" onclick={cancel}>Cancel</button>
        {#if needAck > 0}
          <button class="btn primary" disabled data-testid="confirm">
            {needAck === 1 ? '1 item needs acknowledgement' : `${needAck} items need acknowledgement`}
          </button>
        {:else if permanent}
          <HoldButton onconfirm={confirm} disabled={busy}>
            <Icon name="trash" size={16} /> Hold to delete {formatBytes(plan.total)} permanently
          </HoldButton>
        {:else}
          <button class="btn primary" onclick={confirm} disabled={busy} data-testid="confirm">
            <Icon name="trash" size={16} /> Move {formatBytes(plan.total)} to the Recycle Bin
          </button>
        {/if}
      </footer>
    {/if}
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 50;
    display: grid;
    place-items: center;
    padding: 28px;
    background: rgb(10 12 18 / 45%);
    backdrop-filter: blur(3px);
    animation: fade 140ms ease-out;
  }
  @keyframes fade {
    from {
      opacity: 0;
    }
  }
  .dialog {
    width: min(860px, 100%);
    max-height: 100%;
    display: flex;
    flex-direction: column;
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  .head {
    display: flex;
    justify-content: space-between;
    gap: 16px;
    padding: 22px 24px 14px;
  }
  .head h1 {
    font-size: 22px;
  }
  .head p {
    margin-top: 2px;
  }
  .close {
    width: 32px;
    padding: 0;
  }
  .summary {
    display: grid;
    grid-template-columns: 1fr 1fr 1.4fr;
    gap: 10px;
    padding: 0 24px 14px;
  }
  .stat {
    display: grid;
    gap: 2px;
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--surface-2);
    border: 1px solid var(--border);
    font-size: 12px;
  }
  .stat strong {
    font-family: var(--font-display);
    font-size: 20px;
    display: flex;
    gap: 8px;
    align-items: center;
  }
  .dest.perm {
    background: var(--danger-soft);
    color: var(--danger-text);
    border-color: color-mix(in srgb, var(--tier-danger) 40%, transparent);
  }
  .body {
    flex: 1;
    overflow: auto;
    padding: 4px 24px 18px;
    display: grid;
    gap: 14px;
    align-content: start;
    border-top: 1px solid var(--border);
    padding-top: 16px;
  }
  .callout {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px 14px;
    border-radius: 10px;
    background: var(--surface-2);
    font-size: 13.5px;
  }
  .callout.danger {
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .dropped {
    margin: 4px 0 0;
    padding-left: 18px;
    font-size: 12.5px;
  }
  .group h2 {
    display: flex;
    align-items: center;
    gap: 10px;
    margin-bottom: 8px;
    font-size: 14px;
  }
  .gsum {
    font-size: 12.5px;
    font-weight: 500;
  }
  .group ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: grid;
    gap: 6px;
  }
  .item {
    border: 1px solid var(--border);
    border-left: 3px solid var(--c);
    border-radius: 10px;
    padding: 10px 12px;
    background: var(--surface);
  }
  .line {
    display: flex;
    align-items: center;
    gap: 12px;
  }
  .names {
    flex: 1;
    min-width: 0;
    display: grid;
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
  .perm-tag {
    display: inline-flex;
    gap: 4px;
    align-items: center;
    font-size: 11.5px;
    font-weight: 700;
    padding: 2px 8px;
    border-radius: 999px;
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .admin {
    color: var(--text-3);
  }
  .size {
    font-weight: 650;
    min-width: 70px;
    text-align: right;
  }
  .rm {
    width: 30px;
    padding: 0;
    color: var(--text-3);
  }
  .warn {
    margin-top: 10px;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--warn-soft);
    display: grid;
    gap: 6px;
    font-size: 13px;
  }
  .ack {
    display: flex;
    gap: 8px;
    align-items: center;
    font-weight: 650;
    cursor: pointer;
    margin-top: 2px;
  }
  .foot {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    padding: 14px 24px;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }
  .err {
    margin-right: auto;
    display: flex;
    gap: 6px;
    align-items: center;
    color: var(--danger-text);
    font-size: 13px;
  }
</style>
