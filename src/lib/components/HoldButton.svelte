<script lang="ts">
  // A destructive confirm that must be held for `ms` (spec: permanent delete
  // needs a deliberate action). Mouse, touch, and Space/Enter all work.
  import type { Snippet } from 'svelte';

  let {
    ms = 2000,
    disabled = false,
    onconfirm,
    children,
  }: { ms?: number; disabled?: boolean; onconfirm: () => void; children: Snippet } = $props();

  let progress = $state(0);
  let raf = 0;
  let started = 0;

  function start() {
    if (disabled || raf) return;
    started = performance.now();
    const tick = () => {
      progress = Math.min(1, (performance.now() - started) / ms);
      if (progress >= 1) {
        raf = 0;
        progress = 0;
        onconfirm();
        return;
      }
      raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
  }

  function cancel() {
    if (raf) cancelAnimationFrame(raf);
    raf = 0;
    progress = 0;
  }

  function key(e: KeyboardEvent, down: boolean) {
    if (e.key !== ' ' && e.key !== 'Enter') return;
    e.preventDefault();
    if (down && !e.repeat) start();
    if (!down) cancel();
  }
</script>

<button
  class="btn danger hold"
  {disabled}
  data-testid="hold-confirm"
  aria-describedby="hold-hint"
  onpointerdown={start}
  onpointerup={cancel}
  onpointerleave={cancel}
  onkeydown={(e) => key(e, true)}
  onkeyup={(e) => key(e, false)}
  onblur={cancel}
>
  <span class="fill" style:transform="scaleX({progress})"></span>
  <span class="label">{@render children()}</span>
</button>
<span id="hold-hint" class="sr">Press and hold for {ms / 1000} seconds to confirm</span>

<style>
  .hold {
    position: relative;
    overflow: hidden;
    user-select: none;
    touch-action: none;
  }
  .fill {
    position: absolute;
    inset: 0;
    background: rgb(0 0 0 / 28%);
    transform-origin: left;
    pointer-events: none;
  }
  .label {
    position: relative;
    display: inline-flex;
    gap: 7px;
    align-items: center;
  }
  .sr {
    position: absolute;
    width: 1px;
    height: 1px;
    overflow: hidden;
    clip: rect(0 0 0 0);
  }
</style>
