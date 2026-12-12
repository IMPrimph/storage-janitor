// Synthetic Windows scan for browser development on a Mac. Never loaded by desktop builds.
import type { BoxDetail, CategorySummary, Home, Overview } from "./api";

const gb = 1e9;
const profile = "/Users/Test";
function item(path: string, title: string, category: string, size: number, verdict: BoxDetail["explanation"]["verdict"]): BoxDetail {
  return { path, name: path.split("/").pop()!, bytes: size * gb, fileCount: 125, unreadableFolders: 0,
    isFolder: !path.endsWith(".msi"), leftover: false,
    explanation: { path, title, category, verdict, description: title, why: verdict === "safe" ? "The app can download these files again." : null } };
}
const cache = item(profile + "/AppData/Local/pip/Cache", "Python package cache", "caches", 3.2, "safe");
const installer = item(profile + "/Downloads/Editor.msi", "Editor installer", "downloads", 1.4, "review");
const files = [item("/Windows", "Windows system files", "system", 31, "keep"), item("/Program Files", "Installed apps", "applications", 18, "keep"),
  item(profile + "/Documents", "Documents", "documents", 14.4, "keep"), cache, installer];
const disk = { containerBytes: 128 * gb, freeBytes: 56 * gb, purgeableBytes: 0, otherVolumesBytes: 0,
  volumes: [{ label: "C:\\", mountPoint: "/", usedBytes: 72 * gb }], localSnapshots: [] };
const categories: CategorySummary[] = files.map(f => ({ id: f.explanation.category, name: f.explanation.title,
  description: f.explanation.description, bytes: f.bytes, fileCount: f.fileCount, safeBytes: f === cache ? f.bytes : 0, systemData: false }));
const home: Home = { totalBytes: disk.containerBytes, freeBytes: disk.freeBytes, usedBytes: 72 * gb, purgeableBytes: 0,
  safe: [cache], safeBytes: cache.bytes, freeNowBytes: cache.bytes, fullDiskAccess: null, partial: false, shrinkable: [],
  recommendations: [{ id: "installers", title: "Installers and archives in Downloads", detail: "Review installers you have already used.", action: "review", items: [installer], itemCount: 1, bytes: installer.bytes }] };
const overview: Overview = { disk, categories, biggest: files, fullDiskAccess: null, partial: false, unreadableFolders: 3,
  scannedBytes: 68 * gb, notVisibleBytes: 4 * gb };

const drives = [
  { root: "C:\\", id: "system", system: true, removable: false, capacity: 128 * gb, free: 56 * gb },
  { root: "D:\\", id: "data", system: false, removable: false, capacity: 512 * gb, free: 344 * gb },
];
const appData = {path: "/Users/Test/AppData/Roaming/Code", bytes: 0.12 * gb};
const apps = [
  { name: "Visual Studio Code", path: "app:desktop:user:Code", bytes: 0.43 * gb, dataBytes: appData.bytes,
    data: [appData], needsAdmin: false, lastUsed: "2025-03-02 07:30:00 +0000", bundleId: "Code.exe" },
  { name: "Calculator", path: "app:package:Calculator", bytes: 0.04 * gb, dataBytes: 0,
    data: [], needsAdmin: false, lastUsed: null, bundleId: null, packaged: true },
];
let dataDrive = false;
const video = item("/Videos", "Videos", "photos", 168, "keep");
export function windowsFixture(command: string, args: Record<string, unknown> | undefined): unknown {
  if (command === "start_scan") dataDrive = args?.driveId === "data";
  if (dataDrive) {
    if (command === "get_home") return { ...home, totalBytes: drives[1].capacity, freeBytes: drives[1].free, usedBytes: video.bytes,
      safe: [], safeBytes: 0, freeNowBytes: 0, recommendations: [] };
    if (command === "get_overview") return { ...overview, scannedBytes: video.bytes, notVisibleBytes: 0, biggest: [video],
      categories: [{ ...categories[0], id: "photos", name: "Videos", bytes: video.bytes }],
      disk: { ...disk, containerBytes: drives[1].capacity, freeBytes: drives[1].free,
        volumes: [{ label: drives[1].root, mountPoint: "/", usedBytes: video.bytes }] }};
  }
  switch (command) {
    case "get_drives": return drives;
    case "plugin:updater|check": return null;
    case "get_app_icon": return null;
    case "scan_progress": return { files: 281265, bytes: 61 * gb, current: "Documents",
      found: [["Windows", 31 * gb], ["Program Files", 18 * gb], ["Downloads", 1.4 * gb]] };
    case "get_home": return home;
    case "get_overview": return overview;
    case "get_disk": return disk;
    case "get_history": return [];
    case "get_growth": return { since: null, items: [], grewBytes: 0, itemCount: 0 };
    case "get_exclusions": return [];
    case "get_access": return null;
    case "get_apps": return apps;
    case "get_category": {
      const boxes = (dataDrive ? [video] : files).filter(f => f.explanation.category === args?.id);
      return { id: args?.id, boxes, bytes: boxes.reduce((sum, f) => sum + f.bytes, 0), moreCount: 0, moreBytes: 0 };
    }
    case "get_tree": {
      const path = String(args?.path || "/");
      const children = new Map<string, { name: string; path: string; size: number; isDir: boolean; fileCount: number; unreadableFolders: number; explanation: BoxDetail["explanation"] | null }>();
      const prefix = path === "/" ? "/" : path + "/";
      for (const f of (dataDrive ? [video] : files).filter(f => f.path.startsWith(prefix))) {
        const name = f.path.slice(prefix.length).split("/")[0];
        const child = children.get(name) ?? { name, path: prefix + name, size: 0, isDir: true, fileCount: 0, unreadableFolders: 0, explanation: null };
        child.size += f.bytes;
        if (child.path === f.path) { child.explanation = f.explanation; child.isDir = f.isFolder; }
        children.set(name, child);
      }
      return { path, children: [...children.values()], size: [...children.values()].reduce((sum, f) => sum + f.size, 0) };
    }
    case "get_fixes": return [
      { id: "storage", title: "Windows Storage settings", detail: "Review temporary files, update files and Storage Sense.", action: "Open Storage settings" },
      { id: "restore", title: "Restore points", detail: "Review the space reserved for previous versions.", action: "Manage" },
      { id: "index", title: "Windows Search index", detail: "Change which folders Windows indexes.", action: "Indexing options" },
      { id: "bin", title: "Recycle Bin", detail: "Restore items or empty the bin to reclaim their space.", action: "Open Recycle Bin" },
    ].filter(f => !dataDrive || !["storage", "index"].includes(f.id)).map(f => ({ ...f, bytes: null, commands: [], needsPassword: false, removes: false, consequence: "Windows opens a separate window where you can review and choose items." }));
    case "run_fix": return { freedBytes: 0, message: "The Windows app opens this system window.", logError: null };
    case "get_memory_now": return { pressure: 1, freePercent: 42, swapUsed: 0, apps: [{ name: "msedge.exe", bytes: 2.5 * gb, canQuit: true }] };
    case "get_memory_history": return { alerts: [], restarts: [] };
    case "preview_removal": return [...files, ...apps, appData].filter(f => (args?.paths as string[])?.includes(f.path)).map(f => ({
      uninstall: f.path.startsWith("app:"),
      path: f.path, bytes: f.bytes, disposal: args?.alwaysTrash || f !== cache ? "trash" : "delete", blockedReason: null, runningApp: null }));
    case "remove_items": throw new Error("The Windows browser fixture is read-only.");
    case "plugin:path|resolve_directory": return "C:\\Users\\Test";
    default: return undefined;
  }
}
