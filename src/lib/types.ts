// Mirrors the Rust view types (src-tauri/src/view.rs, commands.rs).

export type Tier = 'SAFE' | 'SAFE*' | 'CAUTION' | 'DANGER' | 'UNKNOWN';
export type NodeKind = 'dir' | 'file' | 'link' | 'inaccessible';

export interface Drive {
  root: string;
  label: string;
  totalBytes: number;
  freeBytes: number;
}

export interface ScanProgress {
  bytes: number;
  items: number;
  inaccessible: number;
  current: string;
  elapsedMs: number;
}

export interface ScanSummary {
  root: string;
  partial: boolean;
  size: number;
  files: number;
  inaccessible: number;
  elapsedMs: number;
  error: string | null;
}

export interface NodeView {
  id: number;
  name: string;
  path: string;
  kind: NodeKind;
  size: number;
  files: number;
  modified: number;
  tier: Tier;
  ruleId: string | null;
  ruleName: string | null;
  category: string | null;
  matchedHere: boolean;
  deletable: boolean;
  action: string | null;
  childCount: number;
  smallBytes: number;
  smallFiles: number;
}

export interface Overview {
  root: NodeView;
  partial: boolean;
  inaccessible: number;
  elapsedMs: number;
  drive: Drive | null;
  reclaimable: { safe: number; safeStar: number; caution: number };
  topFolders: NodeView[];
}

export interface CleanupRow {
  ruleId: string;
  name: string;
  tier: Tier;
  category: string;
  action: string;
  needsAdmin: boolean;
  deletable: boolean;
  size: number;
  locations: NodeView[];
}

export interface CleanupGroup {
  category: string;
  label: string;
  size: number;
  rows: CleanupRow[];
}

export interface Crumb {
  id: number;
  name: string;
}

export interface Children {
  node: NodeView;
  breadcrumb: Crumb[];
  children: NodeView[];
  moreCount: number;
  moreBytes: number;
}

export type FileType =
  | 'video'
  | 'archive'
  | 'disk-image'
  | 'installer'
  | 'document'
  | 'image'
  | 'audio'
  | 'data'
  | 'other';

export interface LargeFile extends NodeView {
  fileType: FileType;
}

export interface DevGroup {
  title: string;
  path: string | null;
  isProject: boolean;
  modified: number;
  stale: boolean;
  size: number;
  items: NodeView[];
}

export interface RuleInfo {
  id: string;
  name: string;
  category: string;
  what: string;
  creator: string;
  ifRemoved: string;
  restore: string;
  action: string;
  needsAdmin: boolean;
  contentsOnly: boolean;
  sources: string[];
}

export interface UnknownFacts {
  size: number;
  files: number;
  modified: number;
  ownerGuess: string | null;
  searchQuery: string;
}

export interface ItemInfo {
  node: NodeView;
  rule: RuleInfo | null;
  insideOf: Crumb | null;
  protected: boolean;
  unknown: UnknownFacts | null;
}

// --- Review and cleanup (src-tauri/src/plan, exec, history) ---------------

export type Destination = 'recycleBin' | 'permanent';

export interface PlanItem {
  id: number;
  name: string;
  path: string;
  size: number;
  /** Unknown items are reviewed as CAUTION. */
  tier: 'SAFE' | 'SAFE*' | 'CAUTION';
  unknown: boolean;
  ruleName: string | null;
  ifRemoved: string | null;
  restore: string | null;
  needsAdmin: boolean;
  contentsOnly: boolean;
  wasLink: boolean;
  largestPart: number;
  /** Windows would delete it for good even with the Recycle Bin chosen. */
  bypassesBin: boolean;
}

export interface Dropped {
  path: string;
  reason: string;
}

export interface Plan {
  token: string;
  destination: Destination;
  items: PlanItem[];
  total: number;
  dropped: Dropped[];
}

export interface CleanProgress {
  done: number;
  total: number;
  current: string;
  freed: number;
}

export type ItemStatus = 'removed' | 'partial' | 'skipped' | 'notStarted';

export interface ItemResult {
  path: string;
  name: string;
  tier: string;
  size: number;
  freed: number;
  status: { kind: ItemStatus };
  skips: { path: string; reason: string }[];
  skippedCount: number;
  restore: string | null;
  destination: Destination;
}

export interface Outcome {
  started: number;
  finished: number;
  destination: Destination;
  freed: number;
  removed: number;
  partial: number;
  skipped: number;
  notStarted: number;
  stopped: boolean;
  items: ItemResult[];
  dropped: Dropped[];
}

export interface CleanDone {
  outcome: Outcome;
  historyId: string | null;
}

export interface HistorySummary {
  id: string;
  finished: number;
  freed: number;
  items: number;
  removed: number;
  skipped: number;
  stopped: boolean;
  destination: Destination;
}

export interface ToolDone {
  tool: string;
  ok: boolean;
  message: string;
}

export interface HistoryEntry {
  id: string;
  outcome: Outcome;
}
