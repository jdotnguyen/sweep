<script lang="ts">
  import type { Snippet } from 'svelte';

  let { title, subtitle = '', actions }: { title: string; subtitle?: string; actions?: Snippet } = $props();
</script>

<header class="head">
  <div>
    <h1>{title}</h1>
    {#if subtitle}<p class="muted">{subtitle}</p>{/if}
  </div>
  {#if actions}<div class="actions">{@render actions()}</div>{/if}
</header>

<style>
  .head {
    display: flex;
    justify-content: space-between;
    align-items: flex-end;
    gap: 16px;
    padding: 28px 32px 18px;
  }
  .head p {
    margin-top: 4px;
    max-width: 640px;
  }
  .actions {
    display: flex;
    gap: 8px;
    align-items: center;
  }
</style>
