<script lang="ts">
  // Explains a native tool and asks before running it (spec: native-tool routing).
  import { onMount } from 'svelte';
  import Icon from '../components/Icon.svelte';
  import { api, type Unlisten } from '../api';
  import { app } from '../state.svelte';
  import { formatBytes } from '../format';
  import { NATIVE_TOOLS } from '../tiers';
  import type { ToolDone } from '../types';

  const req = $derived(app.nativeRequest!);
  const meta = $derived(NATIVE_TOOLS[req.tool]);
  const runs = $derived(req.tool === 'docker-prune' || req.tool === 'dism-cleanup');

  let phase = $state<'confirm' | 'running' | 'done'>('confirm');
  let lines = $state<string[]>([]);
  let done = $state<ToolDone | null>(null);
  let unlisten: Unlisten[] = [];

  const details: Record<string, string[]> = {
    'apps-uninstall': [
      'Opens Windows Settings > Apps.',
      'Find the program there and choose Uninstall. Its own uninstaller removes it cleanly, including shortcuts and settings.',
    ],
    'storage-sense': [
      'Opens Windows Settings > Storage.',
      'Under "Temporary files", tick "Previous Windows installation(s)" and remove them. You won\'t be able to go back to your previous Windows version afterwards.',
    ],
    'disk-cleanup': ['Opens the Windows Disk Cleanup tool.', 'Choose "Clean up system files" to see crash dumps, update leftovers and restore points.'],
    'docker-prune': [
      'Runs "docker system prune -f".',
      'Removes stopped containers, unused networks, dangling images and build cache. Running containers, tagged images in use, and volumes (your databases) are kept.',
      'Docker Desktop must be running.',
    ],
    'dism-cleanup': [
      'Runs "Dism /Online /Cleanup-Image /StartComponentCleanup" with administrator rights — Windows will ask for permission.',
      'Removes superseded versions of Windows components. Installed updates can no longer be uninstalled afterwards.',
      'It can take several minutes.',
    ],
  };

  onMount(() => {
    void Promise.all([
      api.onNativeOutput((l) => (lines = [...lines, l])),
      api.onNativeDone((d) => {
        if (d.tool !== req.tool) return;
        done = d;
        phase = 'done';
      }),
    ]).then((u) => (unlisten = u));
    return () => unlisten.forEach((u) => u());
  });

  async function run() {
    phase = 'running';
    lines = [];
    try {
      await api.runNativeTool(req.tool);
    } catch (e) {
      done = { tool: req.tool, ok: false, message: String(e) };
      phase = 'done';
    }
  }

  function close() {
    app.nativeRequest = null;
  }
</script>

<div class="backdrop">
  <div class="dialog" role="dialog" aria-modal="true" aria-labelledby="tool-title">
    <header>
      <div class="icon"><Icon name="tool" size={20} /></div>
      <div>
        <h1 id="tool-title">{meta?.label ?? 'Windows tool'}</h1>
        <p class="muted mono small">{req.node.path} · {formatBytes(req.node.size)}</p>
      </div>
    </header>

    <div class="body">
      <p class="lead">Sweep doesn't delete this as files. The right way to clean it is a tool built for the job:</p>
      <ul>
        {#each details[req.tool] ?? [meta?.description ?? ''] as d (d)}<li>{d}</li>{/each}
      </ul>

      {#if runs && phase !== 'confirm'}
        <pre class="log mono" aria-label="Tool output" aria-live="polite">{lines.join('\n') || 'Starting…'}</pre>
      {/if}

      {#if done}
        <p class="result" class:ok={done.ok} role="status">
          <Icon name={done.ok ? 'check' : 'alert'} size={16} /> {done.message}
        </p>
      {/if}
    </div>

    <footer>
      {#if phase === 'confirm'}
        <button class="btn" onclick={close}>Cancel</button>
        <button class="btn primary" onclick={run}>
          {runs ? 'Run it' : 'Open it'}
        </button>
      {:else if phase === 'running'}
        <span class="faint">Running…</span>
      {:else}
        <button class="btn primary" onclick={close}>Done</button>
      {/if}
    </footer>
  </div>
</div>

<style>
  .backdrop {
    position: fixed;
    inset: 0;
    z-index: 55;
    display: grid;
    place-items: center;
    padding: 28px;
    background: rgb(10 12 18 / 45%);
    backdrop-filter: blur(3px);
  }
  .dialog {
    width: min(620px, 100%);
    background: var(--surface);
    border: 1px solid var(--border);
    border-radius: 16px;
    box-shadow: var(--shadow-lg);
    overflow: hidden;
  }
  header {
    display: flex;
    gap: 14px;
    align-items: center;
    padding: 22px 24px 12px;
  }
  .icon {
    width: 42px;
    height: 42px;
    border-radius: 10px;
    display: grid;
    place-items: center;
    background: var(--accent-soft);
    color: var(--accent);
    flex: none;
  }
  h1 {
    font-size: 19px;
  }
  .small {
    font-size: 12px;
    overflow-wrap: anywhere;
  }
  .body {
    padding: 4px 24px 18px;
    display: grid;
    gap: 10px;
  }
  .lead {
    font-weight: 560;
  }
  ul {
    margin: 0;
    padding-left: 20px;
    display: grid;
    gap: 6px;
    color: var(--text-2);
  }
  .log {
    margin: 0;
    max-height: 200px;
    overflow: auto;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--surface-3);
    font-size: 12px;
    white-space: pre-wrap;
  }
  .result {
    display: flex;
    gap: 8px;
    align-items: center;
    padding: 10px 12px;
    border-radius: 8px;
    background: var(--danger-soft);
    color: var(--danger-text);
  }
  .result.ok {
    background: color-mix(in srgb, var(--tier-safe) 14%, transparent);
    color: var(--text);
  }
  footer {
    display: flex;
    justify-content: flex-end;
    align-items: center;
    gap: 10px;
    padding: 14px 24px;
    border-top: 1px solid var(--border);
    background: var(--surface-2);
  }
</style>
