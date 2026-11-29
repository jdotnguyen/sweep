// In-browser backend over the fixture drive. It mirrors the Rust view logic
// (src-tauri/src/view.rs) closely enough to exercise every screen.

import type { Backend, Unlisten } from '../api';
import type {
  Children,
  CleanDone,
  CleanProgress,
  Dropped,
  HistoryEntry,
  HistorySummary,
  ItemResult,
  Outcome,
  Plan,
  PlanItem,
  ToolDone,
  CleanupGroup,
  CleanupRow,
  DevGroup,
  FileType,
  ItemInfo,
  LargeFile,
  NodeKind,
  NodeView,
  Overview,
  ScanProgress,
  ScanSummary,
  Tier,
} from '../types';
import { DATA_DRIVE, DRIVE, fixture, type F } from './fixture';
import { RULES } from './rules';

interface Node {
  id: number;
  name: string;
  parent: number | null;
  kind: NodeKind;
  size: number;
  files: number;
  modified: number;
  smallBytes: number;
  smallFiles: number;
  children: number[];
  tier: Tier;
  rule: string | null;
  matchedHere: boolean;
  protected: boolean;
}

const DAY = 86_400;
const NOW = Math.floor(Date.UTC(2026, 10, 28) / 1000);

export class FakeDrive {
  nodes: Node[] = [];

  constructor(root: F) {
    this.add(root, null, { tier: 'UNKNOWN', rule: null }, false);
    this.total(0);
  }

  private add(f: F, parent: number | null, inherited: { tier: Tier; rule: string | null }, prot: boolean): number {
    const id = this.nodes.length;
    const isProtected = f.p ?? prot;
    const rule = f.r ?? inherited.rule;
    const ruleTier = f.r ? RULES[f.r]?.tier ?? 'UNKNOWN' : inherited.tier;
    const tier: Tier = isProtected || f.pi ? 'DANGER' : ruleTier;
    const kind: NodeKind = f.k ?? (f.c ? 'dir' : 'file');
    const node: Node = {
      id, name: f.n, parent, kind, size: f.s ?? 0, files: f.c ? 0 : 1,
      modified: f.c ? (f.m !== undefined ? NOW - f.m * DAY : 0) : NOW - (f.m ?? 30) * DAY, smallBytes: 0, smallFiles: 0, children: [],
      tier, rule, matchedHere: !!f.r, protected: (isProtected || !!f.pi) && !(f.r && RULES[f.r]?.action.startsWith('native:')),
    };
    if (kind === 'link') {
      node.size = 0;
      node.files = 0;
    }
    this.nodes.push(node);
    for (const c of f.c ?? []) {
      if (c.n === '(files)') {
        node.smallBytes += c.s ?? 0;
        node.smallFiles += Math.max(1, Math.round((c.s ?? 0) / (180 * 1024)));
        node.modified = Math.max(node.modified, NOW - (c.m ?? 30) * DAY);
        continue;
      }
      const passOn = f.r && RULES[f.r]?.itemOnly ? inherited : { tier: ruleTier, rule };
      node.children.push(this.add(c, id, passOn, isProtected));
    }
    return id;
  }

  private total(id: number): void {
    const n = this.nodes[id];
    if (n.kind === 'file' || n.kind === 'link') return;
    let size = n.smallBytes;
    let files = n.smallFiles;
    let modified = n.modified;
    for (const c of n.children) {
      this.total(c);
      size += this.nodes[c].size;
      files += this.nodes[c].files;
      modified = Math.max(modified, this.nodes[c].modified);
    }
    n.size = size;
    n.files = files;
    n.modified = modified;
    n.children.sort((a, b) => this.nodes[b].size - this.nodes[a].size);
  }

  path(id: number): string {
    const parts: string[] = [];
    let cur: number | null = id;
    while (cur !== null && cur !== 0) {
      parts.push(this.nodes[cur].name);
      cur = this.nodes[cur].parent;
    }
    return 'C:\\' + parts.reverse().join('\\');
  }

  /** Node id for a full path (tests). */
  find(path: string): number {
    const id = this.nodes.findIndex((n) => this.path(n.id).toLowerCase() === path.toLowerCase());
    if (id < 0) throw new Error(`fixture has no ${path}`);
    return id;
  }

  deletable(id: number): boolean {
    const n = this.nodes[id];
    if (id === 0 || n.protected || n.tier === 'DANGER') return false;
    if (!n.rule) return true;
    const action = RULES[n.rule]?.action ?? 'none';
    return n.matchedHere ? action === 'delete' : !action.startsWith('native:');
  }

  view(id: number): NodeView {
    const n = this.nodes[id];
    const rule = n.rule ? RULES[n.rule] : null;
    return {
      id, name: n.name, path: this.path(id), kind: n.kind, size: n.size, files: n.files, modified: n.modified,
      tier: n.tier, ruleId: n.rule, ruleName: rule?.name ?? null, category: rule?.category ?? null,
      matchedHere: n.matchedHere, deletable: this.deletable(id),
      action: n.matchedHere && rule ? rule.action : null,
      childCount: n.children.length, smallBytes: n.smallBytes, smallFiles: n.smallFiles,
    };
  }

  cleanupNodes(): number[] {
    const out: number[] = [];
    const stack: [number, boolean][] = [[0, false]];
    while (stack.length) {
      const [id, covered] = stack.pop()!;
      const n = this.nodes[id];
      const listed = !covered && n.matchedHere && !!n.rule && RULES[n.rule]?.action !== 'none';
      if (listed) out.push(id);
      for (const c of n.children) stack.push([c, covered || listed]);
    }
    return out;
  }
}

const CATEGORY_LABELS: Record<string, string> = {
  'temporary-files': 'Temporary files',
  'browser-caches': 'Browser caches',
  'windows-leftovers': 'Windows leftovers',
  'app-caches': 'App caches',
  games: 'Games',
  developer: 'Developer',
  'user-data': 'Your files',
  system: 'System',
};
const CATEGORY_ORDER = Object.keys(CATEGORY_LABELS);

export function fileType(name: string): FileType {
  const ext = name.includes('.') ? name.split('.').pop()!.toLowerCase() : '';
  const map: Record<string, FileType> = {
    mp4: 'video', mkv: 'video', mov: 'video', avi: 'video', webm: 'video',
    zip: 'archive', '7z': 'archive', rar: 'archive', gz: 'archive', tar: 'archive',
    iso: 'disk-image', vhdx: 'disk-image', vhd: 'disk-image', img: 'disk-image',
    exe: 'installer', msi: 'installer', pdf: 'document', docx: 'document',
    jpg: 'image', png: 'image', raw: 'image', mp3: 'audio', flac: 'audio', sys: 'data', db: 'data',
  };
  return map[ext] ?? 'other';
}

export function createFakeBackend(options: { big?: boolean; scanMs?: number; cleanStepMs?: number } = {}): Backend & { drive: FakeDrive } {
  const big = options.big ?? (typeof location !== 'undefined' && new URLSearchParams(location.search).has('big'));
  const scanMs = options.scanMs ?? (typeof location !== 'undefined' && new URLSearchParams(location.search).has('slowscan') ? 60_000 : 900);
  const drive = new FakeDrive(fixture(big));
  const progressHandlers = new Set<(p: ScanProgress) => void>();
  const doneHandlers = new Set<(s: ScanSummary) => void>();
  let timer: ReturnType<typeof setInterval> | null = null;
  let pending: Plan | null = null;
  let stopRequested = false;
  const cleanStepMs = options.cleanStepMs ?? (typeof location !== 'undefined' && new URLSearchParams(location.search).has('slowclean') ? 1500 : 150);
  const cleanProgress = new Set<(p: CleanProgress) => void>();
  const cleanDone = new Set<(d: CleanDone) => void>();
  const history: HistoryEntry[] = [];
  const nativeOutput = new Set<(line: string) => void>();
  const nativeDone = new Set<(d: ToolDone) => void>();

  const finish = (partial: boolean) => {
    if (timer) clearInterval(timer);
    timer = null;
    const root = drive.nodes[0];
    const summary: ScanSummary = {
      root: 'C:\\', partial, size: root.size, files: root.files, inaccessible: 1, elapsedMs: scanMs, error: null,
    };
    doneHandlers.forEach((h) => h(summary));
  };

  const on = <T>(set: Set<(v: T) => void>, h: (v: T) => void): Promise<Unlisten> => {
    set.add(h);
    return Promise.resolve(() => set.delete(h));
  };

  return {
    drive,
    listDrives: async () => [DRIVE, DATA_DRIVE],
    startScan: async () => {
      const started = Date.now();
      const total = drive.nodes[0].size;
      const paths = ['C:\\Windows\\WinSxS', 'C:\\Program Files\\Adobe', 'C:\\Users\\alex\\AppData\\Local\\Temp', 'C:\\Users\\alex\\Documents\\Git'];
      let tick = 0;
      timer = setInterval(() => {
        const t = Math.min(1, (Date.now() - started) / scanMs);
        progressHandlers.forEach((h) =>
          h({ bytes: Math.round(total * t), items: Math.round(1_307_700 * t), inaccessible: t > 0.5 ? 1 : 0, current: paths[tick++ % paths.length], elapsedMs: Date.now() - started }),
        );
        if (t >= 1) finish(false);
      }, 100);
    },
    cancelScan: async () => {
      if (timer) finish(true);
    },
    onScanProgress: (h) => on(progressHandlers, h),
    onScanDone: (h) => on(doneHandlers, h),
    pickFolder: async () => 'C:\\Users\\alex\\Documents',

    getOverview: async (): Promise<Overview> => {
      const reclaimable = { safe: 0, safeStar: 0, caution: 0 };
      for (const id of drive.cleanupNodes()) {
        if (!drive.deletable(id)) continue;
        const n = drive.nodes[id];
        if (n.tier === 'SAFE') reclaimable.safe += n.size;
        if (n.tier === 'SAFE*') reclaimable.safeStar += n.size;
        if (n.tier === 'CAUTION') reclaimable.caution += n.size;
      }
      return {
        root: drive.view(0), partial: false, inaccessible: 1, elapsedMs: scanMs, drive: DRIVE, reclaimable,
        topFolders: drive.nodes[0].children.slice(0, 8).map((c) => drive.view(c)),
      };
    },

    getCleanupGroups: async (): Promise<CleanupGroup[]> => {
      const byRule = new Map<string, number[]>();
      for (const id of drive.cleanupNodes()) {
        const rule = drive.nodes[id].rule!;
        byRule.set(rule, [...(byRule.get(rule) ?? []), id]);
      }
      const groups = new Map<string, CleanupGroup>();
      for (const [ruleId, ids] of byRule) {
        const rule = RULES[ruleId];
        const locations = ids.map((id) => drive.view(id)).sort((a, b) => b.size - a.size);
        const size = locations.reduce((s, l) => s + l.size, 0);
        const row: CleanupRow = {
          ruleId, name: rule.name, tier: rule.tier, category: rule.category, action: rule.action,
          needsAdmin: rule.needsAdmin, deletable: locations.some((l) => l.deletable), size, locations,
        };
        const g = groups.get(rule.category) ?? { category: rule.category, label: CATEGORY_LABELS[rule.category] ?? 'Other', size: 0, rows: [] };
        g.size += size;
        g.rows.push(row);
        groups.set(rule.category, g);
      }
      return [...groups.values()]
        .map((g) => ({ ...g, rows: g.rows.sort((a, b) => b.size - a.size) }))
        .sort((a, b) => CATEGORY_ORDER.indexOf(a.category) - CATEGORY_ORDER.indexOf(b.category));
    },

    getChildren: async (id): Promise<Children> => {
      const n = drive.nodes[id];
      const breadcrumb = [];
      let cur: number | null = id;
      while (cur !== null) {
        breadcrumb.unshift({ id: cur, name: drive.nodes[cur].name });
        cur = drive.nodes[cur].parent;
      }
      const shown = n.children.slice(0, 400);
      const rest = n.children.slice(400);
      return {
        node: drive.view(id), breadcrumb, children: shown.map((c) => drive.view(c)),
        moreCount: rest.length, moreBytes: rest.reduce((s, c) => s + drive.nodes[c].size, 0),
      };
    },

    getLargeFiles: async (minSize, type): Promise<LargeFile[]> =>
      drive.nodes
        .filter((n) => n.kind === 'file' && n.size >= minSize && (!type || fileType(n.name) === type))
        .sort((a, b) => b.size - a.size)
        .slice(0, big ? Infinity : 2000)
        .map((n) => ({ ...drive.view(n.id), fileType: fileType(n.name) })),

    getDevJunk: async (): Promise<DevGroup[]> => {
      const projects = new Map<number, number[]>();
      const tools: number[] = [];
      for (const id of drive.cleanupNodes()) {
        const n = drive.nodes[id];
        const rule = RULES[n.rule!];
        if (rule.category !== 'developer') continue;
        if (rule.byName && n.parent !== null) projects.set(n.parent, [...(projects.get(n.parent) ?? []), id]);
        else tools.push(id);
      }
      const out: DevGroup[] = [...projects].map(([p, items]) => {
        const node = drive.nodes[p];
        const modified = Math.max(0, ...node.children.filter((c) => !items.includes(c)).map((c) => drive.nodes[c].modified));
        return {
          title: ['src-tauri', 'src', 'app', 'client', 'server', 'backend', 'frontend', 'web', 'api'].includes(node.name.toLowerCase()) && node.parent !== null ? `${drive.nodes[node.parent].name} / ${node.name}` : node.name,
          path: drive.path(p), isProject: true, modified,
          stale: modified > 0 && NOW - modified > 90 * DAY,
          size: items.reduce((s, i) => s + drive.nodes[i].size, 0), items: items.map((i) => drive.view(i)),
        };
      });
      out.sort((a, b) => b.size - a.size);
      if (tools.length) {
        const items = tools.map((i) => drive.view(i)).sort((a, b) => b.size - a.size);
        out.push({ title: 'Tool caches and SDKs', path: null, isProject: false, modified: 0, stale: false, size: items.reduce((s, i) => s + i.size, 0), items });
      }
      return out;
    },

    getInfo: async (id): Promise<ItemInfo> => {
      const n = drive.nodes[id];
      const rule = n.rule ? RULES[n.rule] : null;
      let insideOf = null;
      if (rule && !n.matchedHere) {
        let cur = n.parent;
        while (cur !== null) {
          const p = drive.nodes[cur];
          if (p.matchedHere && p.rule === n.rule) {
            insideOf = { id: cur, name: p.name };
            break;
          }
          cur = p.parent;
        }
      }
      const path = drive.path(id);
      const appData = path.match(/AppData\\(Local|Roaming)\\([^\\]+)/);
      return {
        node: drive.view(id),
        rule: rule ? { ...rule } : null,
        insideOf,
        protected: n.protected,
        unknown: n.tier === 'UNKNOWN'
          ? {
              size: n.size, files: n.files, modified: n.modified,
              ownerGuess: appData ? appData[2] : null,
              searchQuery: appData ? `"${n.name}" AppData ${appData[1]} folder` : `"${n.name}" folder`,
            }
          : null,
      };
    },

    reveal: async () => {},
    openSearch: async () => {},

    // --- Review and cleanup: the same rules as src-tauri/src/plan ------------
    createPlan: async (ids, permanent): Promise<Plan> => {
      const items: PlanItem[] = [];
      const dropped: Dropped[] = [];
      const chosen: number[] = [];
      const depth = (id: number) => drive.path(id).split('\\').length;
      for (const id of [...new Set(ids)].sort((a, b) => depth(a) - depth(b))) {
        const path = drive.path(id);
        if (!drive.deletable(id)) {
          dropped.push({ path, reason: 'Sweep never deletes this' });
          continue;
        }
        if (chosen.some((c) => path.toLowerCase().startsWith(drive.path(c).toLowerCase() + '\\'))) continue;
        chosen.push(id);
        const n = drive.nodes[id];
        const rule = n.rule ? RULES[n.rule] : null;
        const contentsOnly = n.matchedHere && !!rule?.contentsOnly;
        const largestPart = contentsOnly ? (n.children[0] !== undefined ? drive.nodes[n.children[0]].size : 1 << 20) : n.size;
        items.push({
          id, name: n.name, path, size: n.size,
          tier: n.tier === 'UNKNOWN' ? 'CAUTION' : (n.tier as PlanItem['tier']),
          unknown: n.tier === 'UNKNOWN', ruleName: rule?.name ?? null,
          ifRemoved: rule?.ifRemoved ?? null, restore: rule?.restore ?? null,
          needsAdmin: !!rule?.needsAdmin, contentsOnly, wasLink: n.kind === 'link', largestPart,
          bypassesBin: !permanent && largestPart > FAKE_BIN_MAX,
        });
      }
      const order = { SAFE: 0, 'SAFE*': 1, CAUTION: 2 } as const;
      items.sort((a, b) => order[a.tier] - order[b.tier] || b.size - a.size);
      pending = {
        token: Math.random().toString(16).slice(2).padEnd(32, '0'),
        destination: permanent ? 'permanent' : 'recycleBin',
        items, total: items.reduce((s, i) => s + i.size, 0), dropped,
      };
      return structuredClone(pending);
    },
    discardPlan: async () => {
      pending = null;
    },
    executePlan: async (token, acknowledged, confirmedPermanent) => {
      if (!pending) throw 'There is no reviewed plan to run. Open the review screen first.';
      if (token !== pending.token) throw 'This plan is out of date or was already used. Review again.';
      const missing = pending.items.filter((i) => i.tier === 'CAUTION' && !acknowledged.includes(i.id));
      if (missing.length) throw `${missing.length} item(s) need acknowledgement before cleaning`;
      const permanent = pending.destination === 'permanent' || pending.items.some((i) => i.bypassesBin);
      if (permanent && !confirmedPermanent) throw 'Some items will be deleted permanently. Confirm that on the review screen first.';
      const plan = pending;
      pending = null;
      stopRequested = false;
      void simulateCleanup(plan);
    },
    stopCleanup: async () => {
      stopRequested = true;
    },
    onCleanProgress: (h) => on(cleanProgress, h),
    onCleanDone: (h) => on(cleanDone, h),
    historyList: async (): Promise<HistorySummary[]> =>
      history.map((e) => ({
        id: e.id, finished: e.outcome.finished, freed: e.outcome.freed, items: e.outcome.items.length,
        removed: e.outcome.removed, skipped: e.outcome.skipped + e.outcome.partial, stopped: e.outcome.stopped,
        destination: e.outcome.destination,
      })),
    historyGet: async (id) => {
      const e = history.find((h) => h.id === id);
      if (!e) throw 'No such history entry';
      return structuredClone(e);
    },
    historyClear: async () => {
      history.length = 0;
    },
    openRecycleBin: async () => {},
    runNativeTool: async (tool) => {
      const lines: Record<string, string[]> = {
        'docker-prune': ['Deleted Containers:', 'f3a9c1e0b2d4', 'Deleted Images:', 'untagged: node:18-alpine', 'Total reclaimed space: 6.42GB'],
        'dism-cleanup': ['Deployment Image Servicing and Management tool', '[==========================100.0%==========================]', 'The operation completed successfully.'],
      };
      const messages: Record<string, string> = {
        'apps-uninstall': 'Settings > Apps is open. Uninstall the program there.',
        'storage-sense': 'Storage settings are open. Use "Temporary files" > "Previous Windows installation(s)".',
        'disk-cleanup': 'Disk Cleanup is open. Choose "Clean up system files" to see everything.',
        'docker-prune': 'Docker removed unused images, stopped containers and build cache.',
        'dism-cleanup': 'DISM finished cleaning up the component store.',
      };
      for (const [i, line] of (lines[tool] ?? []).entries()) setTimeout(() => nativeOutput.forEach((h) => h(line)), 60 * (i + 1));
      setTimeout(() => nativeDone.forEach((h) => h({ tool, ok: tool in messages, message: messages[tool] ?? 'Unknown tool' })), 60 * ((lines[tool]?.length ?? 0) + 2));
    },
    onNativeOutput: (h) => on(nativeOutput, h),
    onNativeDone: (h) => on(nativeDone, h),
  };

  async function simulateCleanup(plan: Plan) {
    const started = Math.floor(Date.now() / 1000);
    const results: ItemResult[] = [];
    let freed = 0;
    for (const [i, item] of plan.items.entries()) {
      cleanProgress.forEach((h) => h({ done: i, total: plan.items.length, current: item.path, freed }));
      await new Promise((r) => setTimeout(r, cleanStepMs));
      if (stopRequested) break;
      // Temp folders always have a file or two in use.
      const locked = item.contentsOnly && item.path.endsWith('\\Temp');
      const itemFreed = locked ? item.size - 48 * 1024 * 1024 : item.size;
      freed += itemFreed;
      results.push({
        path: item.path, name: item.name, tier: item.tier, size: item.size, freed: itemFreed,
        status: { kind: locked ? 'partial' : 'removed' },
        skips: locked ? [{ path: item.path + '\\~DF3A21.tmp', reason: 'In use' }, { path: item.path + '\\chrome_installer.log', reason: 'In use' }] : [],
        skippedCount: locked ? 2 : 0, restore: item.restore,
        destination: item.bypassesBin ? 'permanent' : plan.destination,
      });
    }
    for (const item of plan.items.slice(results.length)) {
      results.push({
        path: item.path, name: item.name, tier: item.tier, size: item.size, freed: 0,
        status: { kind: 'notStarted' }, skips: [], skippedCount: 0, restore: item.restore, destination: plan.destination,
      });
    }
    cleanProgress.forEach((h) => h({ done: results.length, total: plan.items.length, current: '', freed }));
    const count = (k: string) => results.filter((r) => r.status.kind === k).length;
    const outcome: Outcome = {
      started, finished: Math.floor(Date.now() / 1000), destination: plan.destination, freed,
      removed: count('removed'), partial: count('partial'), skipped: count('skipped'), notStarted: count('notStarted'),
      stopped: stopRequested, items: results, dropped: [],
    };
    const id = `${outcome.finished}-${Math.floor(Math.random() * 65536).toString(16)}`;
    history.unshift({ id, outcome });
    cleanDone.forEach((h) => h({ outcome: structuredClone(outcome), historyId: id }));
  }
}

/** The fixture drive's Recycle Bin holds 13 GB, so the 13.3 GB Rust target exceeds it. */
const FAKE_BIN_MAX = 13 * 1024 ** 3;
