import { invoke } from "@tauri-apps/api/core";

export type Verdict = "safe" | "review" | "keep";

export interface VolumeUsage {
  label: string;
  mountPoint: string;
  usedBytes: number;
}

export interface DiskBreakdown {
  containerBytes: number;
  freeBytes: number;
  purgeableBytes: number;
  volumes: VolumeUsage[];
  otherVolumesBytes: number;
  localSnapshots: string[];
}

export interface Explanation {
  path: string;
  category: string;
  title: string;
  verdict: Verdict;
  description: string;
  why?: string | null;
  apps?: string[];
}

export interface BoxDetail {
  path: string;
  name: string;
  bytes: number;
  fileCount: number;
  unreadableFolders: number;
  isFolder: boolean;
  explanation: Explanation;
  /** Data left behind by an app that's no longer installed. */
  leftover: boolean;
}

export interface Recommendation {
  id: string;
  title: string;
  detail: string;
  bytes: number;
  action: "review" | "allowAccess";
  items: BoxDetail[];
  itemCount: number;
  /** Needs a licence: the size and count are known, the items are withheld. */
  locked: boolean;
}

export interface Fix {
  id: string;
  title: string;
  detail: string;
  /** Known size; null when macOS doesn't report one (snapshots). */
  bytes: number | null;
  /** The button label, or null when the app can only explain. */
  action: string | null;
  consequence: string;
  needsPassword: boolean;
  /** Whether going ahead removes something (measuring doesn't). */
  removes: boolean;
  locked: boolean;
}

export interface FixReport {
  freedBytes: number;
  message: string;
  /** Set when the fix ran but History couldn't be written. */
  logError: string | null;
}

export interface GrownItem extends BoxDetail {
  grewBytes: number;
}

export interface Growth {
  /** When the scan being compared against was made; null when there is no earlier scan yet. */
  since: string | null;
  grewBytes: number;
  itemCount: number;
  items: GrownItem[];
  locked: boolean;
}

export interface Licence {
  licensed: boolean;
  licenceId: string | null;
  issued: string | null;
  allowanceBytes: number;
  allowanceUsed: number;
  /** What the free version may still remove; null when licensed. */
  allowanceLeft: number | null;
}

export interface Home {
  totalBytes: number;
  usedBytes: number;
  freeBytes: number;
  purgeableBytes: number;
  safe: BoxDetail[];
  safeBytes: number;
  /** What removing the safe items frees right now: those not held back by an open app or the free limit. */
  freeNowBytes: number;
  /** Safe items the free version leaves out; 0 with a license. */
  overFreeLimitBytes: number;
  recommendations: Recommendation[];
  /** Big things marked Keep, with advice on making them smaller. The app never removes these. */
  shrinkable: BoxDetail[];
  fullDiskAccess: boolean | null;
  /** The scan was stopped early: numbers are incomplete. */
  partial: boolean;
}

export interface AppRow {
  name: string;
  bundleId: string | null;
  path: string;
  lastUsed: string | null;
  needsAdmin: boolean;
  bytes: number;
  dataBytes: number;
  data: { path: string; bytes: number }[];
}

export interface CategorySummary {
  id: string;
  name: string;
  description: string;
  systemData: boolean;
  bytes: number;
  fileCount: number;
  safeBytes: number;
}

export interface Overview {
  disk: DiskBreakdown | null;
  scannedBytes: number;
  unreadableFolders: number;
  notVisibleBytes: number;
  fullDiskAccess: boolean | null;
  categories: CategorySummary[];
  biggest: BoxDetail[];
  partial: boolean;
}

export interface CategoryDetail {
  id: string;
  bytes: number;
  boxes: BoxDetail[];
  moreCount: number;
  moreBytes: number;
}

export interface ScanSummary {
  sizeBytes: number;
  fileCount: number;
  unreadableFolders: number;
  cancelled: boolean;
}

export interface LiveProgress {
  files: number;
  bytes: number;
  /** The area being read now. */
  current: string;
  /** The biggest areas finished so far: [name, bytes], largest first. */
  found: [string, number][];
}

export interface RemovalProgress {
  done: number;
  total: number;
  path: string;
}

export interface TreeChild {
  name: string;
  path: string;
  size: number;
  isDir: boolean;
  fileCount: number;
  unreadableFolders: number;
  explanation: Explanation | null;
}

export interface TreeListing {
  path: string;
  size: number;
  children: TreeChild[];
}

export interface AuditEntry {
  operationId: string;
  timestamp: string;
  trigger: string;
  path: string;
  bytesFreed: number;
  status: string;
  regenerates: boolean;
  /** Counted against the free allowance. */
  metered: boolean;
}

export interface MemoryWatch {
  /** The user turned it on. */
  enabled: boolean;
  /** macOS says the watcher is running now. */
  running: boolean;
}

export interface MemoryNow {
  /** 1 fine, 2 low, 4 critically low. */
  pressure: number;
  freePercent: number;
  swapUsed: number;
  apps: { name: string; bytes: number; canQuit: boolean }[];
}

export interface MemoryRestart {
  /** Unix seconds of the last sample before the restart. */
  time: number;
  pressure: number;
  freePercent: number;
  swapUsed: number;
  swapTotal: number;
  apps: { name: string; bytes: number; grew: number | null }[];
}

export interface MemoryHistory {
  restarts: MemoryRestart[];
  /** [Unix seconds, text], newest first. */
  alerts: [number, string][];
}

export type Disposal = "delete" | "trash";

export interface RemovalPreviewItem {
  path: string;
  bytes: number;
  disposal: Disposal;
  blockedReason: string | null;
  runningApp: string | null;
  /** Skipped only because the free version doesn't cover it. */
  needsLicence: boolean;
}

export type CleanOutcome =
  | { status: "deleted"; bytesFreed: number }
  | { status: "trashed"; bytes: number }
  | { status: "rejected"; reason: string }
  | { status: "failed"; message: string; bytesFreed: number };

export interface RemovalReport {
  results: { path: string; outcome: CleanOutcome }[];
  freedBytes: number;
  trashedBytes: number;
  /** Set when History couldn't be written: the batch stopped there, and the rest is in `skipped`. */
  logError: string | null;
  /** Everything left untouched (rejected, failed, or over the free limit), each with a plain reason. */
  skipped: { path: string; reason: string }[];
}

export const api = {
  startScan: () => invoke<ScanSummary>("start_scan"),
  cancelScan: () => invoke<void>("cancel_scan"),
  scanProgress: () => invoke<LiveProgress>("scan_progress"),
  disk: () => invoke<DiskBreakdown | null>("get_disk"),
  home: () => invoke<Home | null>("get_home"),
  overview: () => invoke<Overview | null>("get_overview"),
  category: (id: string) => invoke<CategoryDetail | null>("get_category", { id, limit: 400 }),
  tree: (path: string | null) => invoke<TreeListing | null>("get_tree", { path }),
  apps: () => invoke<AppRow[]>("get_apps"),
  appIcon: (path: string) => invoke<string | null>("get_app_icon", { path }),
  quitApp: (name: string) => invoke<void>("quit_app", { name }),
  history: () => invoke<AuditEntry[]>("get_history"),
  access: () => invoke<boolean | null>("get_access"),
  fixes: () => invoke<Fix[]>("get_fixes"),
  runFix: (id: string) => invoke<FixReport>("run_fix", { id }),
  growth: () => invoke<Growth | null>("get_growth"),
  exclusions: () => invoke<string[]>("get_exclusions"),
  setExcluded: (path: string, excluded: boolean) => invoke<string[]>("set_excluded", { path, excluded }),
  lowDiskWarning: () => invoke<boolean>("get_low_disk_warning"),
  setLowDiskWarning: (enabled: boolean) => invoke<boolean>("set_low_disk_warning", { enabled }),
  memoryWatch: () => invoke<MemoryWatch>("get_memory_watch"),
  setMemoryWatch: (enabled: boolean) => invoke<MemoryWatch>("set_memory_watch", { enabled }),
  memoryNow: () => invoke<MemoryNow>("get_memory_now"),
  memoryHistory: () => invoke<MemoryHistory>("get_memory_history"),
  licence: () => invoke<Licence>("get_licence"),
  activateLicence: (key: string) => invoke<Licence>("activate_licence", { key }),
  removeLicence: () => invoke<Licence>("remove_licence"),
  openPurchasePage: () => invoke<void>("open_purchase_page"),
  openAccessSettings: () => invoke<void>("open_full_disk_access_settings"),
  revealInFinder: (path: string) => invoke<void>("reveal_in_finder", { path }),
  previewRemoval: (paths: string[], alwaysTrash: boolean) =>
    invoke<RemovalPreviewItem[]>("preview_removal", { paths, alwaysTrash }),
  removeItems: (paths: string[], alwaysTrash: boolean) => invoke<RemovalReport>("remove_items", { paths, alwaysTrash }),
};
