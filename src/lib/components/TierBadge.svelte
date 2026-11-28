<script lang="ts">
  import { TIERS } from '../tiers';
  import type { Tier } from '../types';

  let { tier, compact = false }: { tier: Tier; compact?: boolean } = $props();
  const meta = $derived(TIERS[tier]);
</script>

<span class="badge" class:compact title={meta.description} style:--c={meta.color} data-tier={tier}>
  <span class="dot"></span>{compact ? meta.short : meta.label}
</span>

<style>
  .badge {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    height: 22px;
    padding: 0 8px 0 7px;
    border-radius: 999px;
    font-size: 12px;
    font-weight: 600;
    color: var(--text);
    background: color-mix(in srgb, var(--c) 14%, transparent);
    border: 1px solid color-mix(in srgb, var(--c) 35%, transparent);
    white-space: nowrap;
    flex: none;
  }
  .compact {
    font-size: 11px;
    letter-spacing: 0.02em;
    height: 20px;
  }
  .dot {
    width: 8px;
    height: 8px;
    border-radius: 50%;
    background: var(--c);
  }
</style>
