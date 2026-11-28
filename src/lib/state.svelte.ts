// App-wide state: which screen is showing, the scan lifecycle, the item in
// the info panel, and the cleanup selection.

import { SvelteMap } from 'svelte/reactivity';
import { api } from './api';
import type { CleanDone, CleanProgress, NodeView, ScanProgress, ScanSummary, Tier } from './types';

export type View = 'overview' | 'cleanup' | 'explorer' | 'large' | 'dev' | 'history' | 'settings';
export type Phase = 'home' | 'scanning' | 'ready';

/** Views where an Unknown item can be selected. */
export const UNKNOWN_SOURCES: View[] = ['explorer', 'large'];

export interface Selected {
  id: number;
  name: string;
  path: string;
  size: number;
  /** Unknown items are reviewed as CAUTION (spec: cleanup-review). */
  tier: Tier;
  ruleName: string | null;
}

/** `child` is `parent` or inside it (Windows paths, case-insensitive). */
export function isWithin(child: string, parent: string): boolean {
  const c = child.toLowerCase();
  const p = parent.toLowerCase().replace(/\\+$/, '');
  return c === p || c.startsWith(p + '\\');
}

export class Selection {
  items = new SvelteMap<number, Selected>();

  get count(): number {
    return this.items.size;
  }

  get total(): number {
    let sum = 0;
    for (const item of this.items.values()) sum += item.size;
    return sum;
  }

  has(id: number): boolean {
    return this.items.has(id);
  }

  /** Adds a deletable item. An item inside one already selected is ignored;
   *  items inside the new one are replaced by it, so nothing counts twice.
   *  Unknown items may only be added one by one from Explorer or Large Files
   *  (spec: cleanup-review). Returns whether the item was added. */
  add(node: NodeView, source: View): boolean {
    if (!node.deletable) return false;
    if (node.tier === 'UNKNOWN' && !UNKNOWN_SOURCES.includes(source)) return false;
    for (const item of this.items.values()) {
      if (isWithin(node.path, item.path)) return false;
    }
    for (const [id, item] of this.items) {
      if (isWithin(item.path, node.path)) this.items.delete(id);
    }
    this.items.set(node.id, {
      id: node.id,
      name: node.name,
      path: node.path,
      size: node.size,
      tier: node.tier === 'UNKNOWN' ? 'UNKNOWN' : node.tier,
      ruleName: node.ruleName,
    });
    return true;
  }

  remove(id: number): void {
    this.items.delete(id);
  }

  toggle(node: NodeView, source: View): void {
    if (this.has(node.id)) this.remove(node.id);
    else this.add(node, source);
  }

  ids(): number[] {
    return [...this.items.keys()];
  }

  /** True when the node is selected, or sits inside a selected item. */
  covers(node: NodeView): boolean {
    if (this.has(node.id)) return true;
    for (const item of this.items.values()) if (isWithin(node.path, item.path)) return true;
    return false;
  }

  clear(): void {
    this.items.clear();
  }
}

class AppState {
  phase = $state<Phase>('home');
  view = $state<View>('overview');
  progress = $state<ScanProgress | null>(null);
  summary = $state<ScanSummary | null>(null);
  scanTarget = $state('');
  scanError = $state<string | null>(null);
  /** Bumped after every scan so views refetch. */
  generation = $state(0);
  infoId = $state<number | null>(null);
  explorerId = $state(0);
  reviewing = $state(false);
  /** A native tool the user asked to run, awaiting confirmation. */
  nativeRequest = $state<{ tool: string; node: NodeView } | null>(null);
  selection = new Selection();
  cleaning = $state<'idle' | 'running' | 'done'>('idle');
  cleanProgress = $state<CleanProgress | null>(null);
  cleanResult = $state<CleanDone | null>(null);
  /** Set after a cleanup: the scan no longer matches the disk. */
  stale = $state(false);

  private listening = false;
  private cleanListening = false;

  /** Subscribes to cleanup events once; call before executing a plan. */
  async listenClean(): Promise<void> {
    if (this.cleanListening) return;
    this.cleanListening = true;
    await api.onCleanProgress((p) => (this.cleanProgress = p));
    await api.onCleanDone((d) => {
      this.cleanResult = d;
      this.cleaning = 'done';
      this.selection.clear();
      this.stale = true;
    });
  }

  beginClean(): void {
    this.cleanProgress = null;
    this.cleanResult = null;
    this.reviewing = false;
    this.cleaning = 'running';
  }

  finishClean(): void {
    this.cleaning = 'idle';
  }

  async startScan(path: string): Promise<void> {
    await this.listen();
    this.scanTarget = path;
    this.scanError = null;
    this.progress = null;
    this.phase = 'scanning';
    try {
      await api.startScan(path);
    } catch (error) {
      this.scanError = String(error);
      this.phase = 'home';
    }
  }

  cancelScan(): void {
    void api.cancelScan();
  }

  private async listen(): Promise<void> {
    if (this.listening) return;
    this.listening = true;
    await api.onScanProgress((p) => (this.progress = p));
    await api.onScanDone((s) => {
      this.summary = s;
      if (s.error) {
        this.scanError = s.error;
        this.phase = 'home';
        return;
      }
      this.selection.clear();
      this.stale = false;
      this.infoId = null;
      this.explorerId = 0;
      this.generation++;
      this.view = 'overview';
      this.phase = 'ready';
    });
  }

  show(view: View): void {
    this.view = view;
  }

  inspect(id: number | null): void {
    this.infoId = id;
  }

  explore(id: number): void {
    this.explorerId = id;
    this.view = 'explorer';
  }

  newScan(): void {
    this.phase = 'home';
  }
}

export const app = new AppState();
