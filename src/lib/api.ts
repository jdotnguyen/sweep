// The one place the UI talks to the backend. Inside the app that is Rust via
// Tauri; in a plain browser (UI tests, `npm run dev`) it is the fixture
// backend in ./fake, so every screen can be exercised without a real disk.

import type {
  Children,
  CleanDone,
  CleanProgress,
  HistoryEntry,
  HistorySummary,
  Plan,
  ToolDone,
  CleanupGroup,
  DevGroup,
  Drive,
  ItemInfo,
  LargeFile,
  Overview,
  ScanProgress,
  ScanSummary,
} from './types';

export type Unlisten = () => void;

export interface Backend {
  listDrives(): Promise<Drive[]>;
  startScan(path: string): Promise<void>;
  cancelScan(): Promise<void>;
  onScanProgress(handler: (p: ScanProgress) => void): Promise<Unlisten>;
  onScanDone(handler: (s: ScanSummary) => void): Promise<Unlisten>;
  pickFolder(): Promise<string | null>;
  getOverview(): Promise<Overview>;
  getCleanupGroups(): Promise<CleanupGroup[]>;
  getChildren(id: number): Promise<Children>;
  getLargeFiles(minSize: number, fileType: string | null): Promise<LargeFile[]>;
  getDevJunk(): Promise<DevGroup[]>;
  getInfo(id: number): Promise<ItemInfo>;
  reveal(path: string): Promise<void>;
  openSearch(query: string): Promise<void>;
  createPlan(ids: number[], permanent: boolean): Promise<Plan>;
  discardPlan(): Promise<void>;
  executePlan(token: string, acknowledged: number[], confirmedPermanent: boolean): Promise<void>;
  stopCleanup(): Promise<void>;
  onCleanProgress(handler: (p: CleanProgress) => void): Promise<Unlisten>;
  onCleanDone(handler: (d: CleanDone) => void): Promise<Unlisten>;
  historyList(): Promise<HistorySummary[]>;
  historyGet(id: string): Promise<HistoryEntry>;
  historyClear(): Promise<void>;
  openRecycleBin(): Promise<void>;
  runNativeTool(tool: string): Promise<void>;
  onNativeOutput(handler: (line: string) => void): Promise<Unlisten>;
  onNativeDone(handler: (d: ToolDone) => void): Promise<Unlisten>;
}

function inTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

async function tauriBackend(): Promise<Backend> {
  const { invoke } = await import('@tauri-apps/api/core');
  const { listen } = await import('@tauri-apps/api/event');
  const { open } = await import('@tauri-apps/plugin-dialog');
  return {
    listDrives: () => invoke('list_drives'),
    startScan: (path) => invoke('start_scan', { path }),
    cancelScan: () => invoke('cancel_scan'),
    onScanProgress: (handler) => listen<ScanProgress>('scan-progress', (e) => handler(e.payload)),
    onScanDone: (handler) => listen<ScanSummary>('scan-done', (e) => handler(e.payload)),
    pickFolder: async () => {
      const picked = await open({ directory: true, multiple: false, title: 'Choose a folder to scan' });
      return typeof picked === 'string' ? picked : null;
    },
    getOverview: () => invoke('get_overview'),
    getCleanupGroups: () => invoke('get_cleanup_groups'),
    getChildren: (id) => invoke('get_children', { id }),
    getLargeFiles: (minSize, fileType) => invoke('get_large_files', { minSize, fileType }),
    getDevJunk: () => invoke('get_dev_junk'),
    getInfo: (id) => invoke('get_info', { id }),
    reveal: (path) => invoke('reveal', { path }),
    openSearch: (query) => invoke('open_search', { query }),
    createPlan: (ids, permanent) => invoke('create_plan', { ids, permanent }),
    discardPlan: () => invoke('discard_plan'),
    executePlan: (token, acknowledged, confirmedPermanent) =>
      invoke('execute_plan', { token, acknowledged, confirmedPermanent }),
    stopCleanup: () => invoke('stop_cleanup'),
    onCleanProgress: (handler) => listen<CleanProgress>('clean-progress', (e) => handler(e.payload)),
    onCleanDone: (handler) => listen<CleanDone>('clean-done', (e) => handler(e.payload)),
    historyList: () => invoke('history_list'),
    historyGet: (id) => invoke('history_get', { id }),
    historyClear: () => invoke('history_clear'),
    openRecycleBin: () => invoke('open_recycle_bin'),
    runNativeTool: (tool) => invoke('run_native_tool', { tool }),
    onNativeOutput: (handler) => listen<string>('native-output', (e) => handler(e.payload)),
    onNativeDone: (handler) => listen<ToolDone>('native-done', (e) => handler(e.payload)),
  };
}

let current: Backend | null = null;
let loading: Promise<Backend> | null = null;

/** The active backend. */
export function backend(): Promise<Backend> {
  if (current) return Promise.resolve(current);
  loading ??= (inTauri() ? tauriBackend() : import('./fake/backend').then((m) => m.createFakeBackend())).then(
    (b) => (current = b),
  );
  return loading;
}

/** Replaces the backend (tests). */
export function setBackend(b: Backend): void {
  current = b;
  loading = null;
}

/** Convenience: `api.getOverview()` etc., resolving the backend first. */
export const api = new Proxy({} as Backend, {
  get(_target, key: keyof Backend) {
    return (...args: unknown[]) =>
      backend().then((b) => (b[key] as (...a: unknown[]) => unknown)(...args));
  },
});
