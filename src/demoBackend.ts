// The website's working demo: the real app's UI over a made-up Mac, kept in memory in the visitor's
// browser. Answers every backend command the way `commands.rs` and `views.rs` do. Touches no file and
// sends nothing. Only `vite build --mode demo` includes it (see main.tsx); the desktop app never does.
// The app's rules are private: this ships to every visitor, so it reads `demo-fixtures/rules.json`, only
// the few the made-up Mac uses. Never import `locations.json` here.

import locations from "../scripts/demo-fixtures/rules.json";
import appsFixture from "../scripts/demo-fixtures/apps.json";
import homeFixture from "../scripts/demo-fixtures/home.json";
import overviewFixture from "../scripts/demo-fixtures/overview.json";
import type { AppRow, BoxDetail, Explanation, Fix, Recommendation, Verdict } from "./api";

type Args = Record<string, unknown> | undefined;

const GIGABYTE = 1e9;
const HOME = "/Users/alex";
const FREE_ALLOWANCE = 2 * GIGABYTE;
const SCAN_MILLISECONDS = 2600;
const FREE_SUGGESTIONS = ["trash", "installers"];
const NOT_IN_DEMO = "This demo runs in your browser, so it can't open Finder. In the app, this shows the item in a Finder window.";

// ── The few rules this made-up Mac needs ───────────────────────────────────────────────────

interface Rule {
  path: string;
  category: string;
  boxes: string;
  title: string;
  verdict: string;
  description: string;
  why?: string;
  apps?: string[];
}

const RULES = (locations.locations as Rule[]).map((rule) => ({
  rule,
  parts: rule.path.replace(/^~/, HOME).split("/").filter(Boolean),
}));

/** The most specific rule that covers `path`, as `explain_path` finds it. */
function ruleFor(path: string): Rule {
  const parts = path.split("/").filter(Boolean);
  let best = RULES[0];
  for (const candidate of RULES) {
    const covers =
      candidate.parts.length <= parts.length && candidate.parts.every((part, index) => part === "*" || part === parts[index]);
    if (covers && candidate.parts.length >= best.parts.length) best = candidate;
  }
  return best.rule;
}

function explanationOf(rule: Rule): Explanation {
  return {
    path: rule.path,
    category: rule.category,
    title: rule.title,
    verdict: rule.verdict as Verdict,
    description: rule.description,
    why: rule.why ?? null,
    apps: rule.apps ?? [],
  };
}

// ── The made-up Mac ───────────────────────────────────────────────────────

function item(path: string, gigabytes: number, overrides: Partial<Explanation> = {}, leftover = false): BoxDetail {
  const name = path.split("/").pop() ?? path;
  return {
    path,
    name,
    bytes: Math.round(gigabytes * GIGABYTE),
    fileCount: Math.max(1, Math.round(gigabytes * 900)),
    unreadableFolders: 0,
    isFolder: !/\.[a-z0-9]{2,5}$/i.test(name) || name.endsWith(".photoslibrary") || name.endsWith(".imovielibrary"),
    explanation: { ...explanationOf(ruleFor(path)), ...overrides },
    leftover,
  };
}

const left = (path: string, gigabytes: number) =>
  item(
    path,
    gigabytes,
    {
      title: "Left behind by a deleted app",
      verdict: "review",
      description: "No installed app seems to use this any more. It was most likely left behind when an app was deleted.",
      why: "Moving it to the Trash is safe to try: if something turns out to need it, drag it back out.",
    },
    true,
  );

const largeFile = (path: string, gigabytes: number, category: string, changed: string) =>
  item(path, gigabytes, {
    category,
    title: "Large file",
    verdict: "review",
    description: `A large file in your folders that hasn't changed in over 6 months. Last changed ${changed}.`,
    why: "Check whether you still need it. Moved to the Trash, it can be restored until you empty the Trash. If this folder syncs with iCloud, removing the file here removes it from your other devices too.",
  });

const BACKUP = `${HOME}/Library/Application Support/MobileSync/Backup`;
const SUPPORT = `${HOME}/Library/Application Support`;

/** What each category holds; whatever a category's total leaves over becomes "small files". */
const BOXES: Record<string, BoxDetail[]> = {
  photos: [item(`${HOME}/Pictures/Photos Library.photoslibrary`, 48.2), item(`${HOME}/Movies/iMovie Library.imovielibrary`, 2.6), item(`${HOME}/Pictures/Screenshots`, 0.9)],
  documents: [
    item(`${HOME}/Documents/Wedding 2023.mov`, 9.4),
    item(`${HOME}/Documents/Zoom`, 5.2),
    item(`${HOME}/Desktop/Client photos`, 4.4),
    item(`${HOME}/Documents/Taxes`, 3.1),
    item(`${HOME}/Documents/University`, 2.8),
    item(`${HOME}/Desktop/Screen Recording.mov`, 1.6),
  ],
  downloads: [
    item(`${HOME}/Downloads/Course videos`, 2.6),
    item(`${HOME}/Downloads/Install Microsoft Office.pkg`, 1.6),
    item(`${HOME}/Downloads/Holiday photos.zip`, 0.9),
    item(`${HOME}/Downloads/Figma.dmg`, 0.3),
    item(`${HOME}/Downloads/Zoom.pkg`, 0.1),
  ],
  music: [item(`${HOME}/Music/Music`, 5.6), item(`${HOME}/Library/Group Containers/243LU875E5.groups.com.apple.podcasts`, 0.4)],
  ios_backups: [item(`${BACKUP}/00008110-001A2D4C1E90801E`, 11.2), item(`${BACKUP}/00008030-000C58E21A04802E`, 5.4), item(`${BACKUP}/00008101-0009354E3C22001E`, 2.3)],
  mail_messages: [
    item(`${HOME}/Library/Messages/Attachments`, 7.6),
    item(`${HOME}/Library/Group Containers/group.net.whatsapp.WhatsApp.shared`, 1.4),
    item(`${HOME}/Library/Mail`, 0.7),
  ],
  icloud: [item(`${HOME}/Library/Mobile Documents/com~apple~CloudDocs`, 4.1)],
  home_other: [item(`${HOME}/Projects`, 3.4), item(`${HOME}/.local`, 0.9)],
  trash: [item(`${HOME}/.Trash/Old holiday video.mov`, 2.4), item(`${HOME}/.Trash/Presentation draft.key`, 0.9), item(`${HOME}/.Trash/Scans`, 0.3)],
  app_data: [
    item(`${SUPPORT}/Steam/steamapps`, 11.8),
    item(`${SUPPORT}/Google/Chrome`, 3.9),
    item(`${SUPPORT}/Spotify`, 1.7),
    item(`${HOME}/Library/Containers/com.apple.Notes`, 0.8),
    left(`${SUPPORT}/com.sparrowmailapp.sparrow`, 0.6),
    left(`${SUPPORT}/com.wunderkinder.wunderlist`, 0.4),
    left(`${HOME}/Library/Containers/com.oldphotoapp.editor`, 0.2),
  ],
  caches: [item(`${HOME}/Library/Caches/com.spotify.client`, 1.1), item(`${HOME}/Library/Caches/com.adobe.Lightroom`, 0.4)],
  logs: [],
  system_files: [item("/System/Library/AssetsV2", 4.6), item("/private/var/db/uuidtext", 2.1), item("/Library/Updates", 1.5)],
  applications: [],
};

const SAFE = homeFixture.safe as unknown as BoxDetail[];
for (const safeItem of SAFE) (BOXES[safeItem.explanation.category] ??= []).push(safeItem);

const LARGE_FILES = [
  largeFile(`${HOME}/Desktop/Client photos/RAW archive.zip`, 3.4, "documents", "March 2024"),
  largeFile(`${HOME}/Documents/Zoom/Team offsite recording.mp4`, 3.1, "documents", "June 2024"),
  largeFile(`${HOME}/Documents/University/Thesis raw data.zip`, 2.4, "documents", "November 2023"),
  largeFile(`${HOME}/Downloads/Course videos/Module 1 to 6.zip`, 2.1, "downloads", "January 2025"),
  largeFile(`${HOME}/Documents/Zoom/Webinar 2023.mp4`, 2.1, "documents", "October 2023"),
  largeFile(`${HOME}/Documents/Taxes/Scans 2019.zip`, 1.1, "documents", "April 2024"),
];

const GROWN: [string, number][] = [
  [`${HOME}/Library/Caches/Google/Chrome`, 2.4],
  [`${HOME}/Library/Messages/Attachments`, 1.3],
  [`${HOME}/Downloads/Course videos`, 0.9],
  [`${SUPPORT}/Steam/steamapps`, 0.7],
];

const SHRINK_PATHS = [`${HOME}/Pictures/Photos Library.photoslibrary`, `${HOME}/Library/Messages/Attachments`];
const CATEGORIES = overviewFixture.categories;
const SYSTEM_DATA = new Set(CATEGORIES.filter((category) => category.systemData).map((category) => category.id));
const daysAgo = (days: number) => new Date(Date.now() - days * 86_400_000);
const stamp = (date: Date) => date.toISOString().replace("T", " ").slice(0, 19) + " +0000";
const UNUSED_APP_NAMES = new Set(["GarageBand", "iMovie", "Skype", "Evernote", "Keynote", "Numbers"]);

/** Each app's size and what it stores, in GB; scaled below so the apps add up to the category's total. */
const APP_SIZES: Record<string, [number, number]> = {
  "Final Cut Pro": [3.4, 0.9], "Microsoft Word": [2.1, 0.2], "Microsoft Excel": [2.0, 0.1], iMovie: [2.8, 0.3], GarageBand: [1.3, 0.2],
  "Google Chrome": [1.4, 0.2], Steam: [0.9, 0.4], Pages: [0.6, 0.1], Numbers: [0.6, 0.1], Keynote: [0.7, 0.2], Slack: [0.5, 0.4],
  Zoom: [0.3, 0.2], Discord: [0.5, 0.3], WhatsApp: [0.4, 0.6], Spotify: [0.4, 0.5], Notion: [0.5, 0.3], Firefox: [0.4, 0.2], Figma: [0.5, 0.2],
  Dropbox: [0.6, 0.2], OBS: [0.5, 0.1], Audacity: [0.2, 0.1], Canva: [0.4, 0.2], Telegram: [0.2, 0.3], Obsidian: [0.3, 0.1], HandBrake: [0.1, 0.1],
  Safari: [0.1, 0.3], VLC: [0.2, 0.1], "1Password": [0.3, 0.1], Kindle: [0.3, 0.2], Skype: [0.3, 0.1], Zotero: [0.2, 0.2], Evernote: [0.4, 0.2],
  Calibre: [0.3, 0.1], Miro: [0.3, 0.1], Signal: [0.3, 0.2], Rectangle: [0.05, 0.01], "The Unarchiver": [0.05, 0.01], "Preview Tools": [0.05, 0.01],
};
const APPLICATIONS_BYTES = CATEGORIES.find((category) => category.id === "applications")?.bytes ?? 0;
const APP_SCALE = APPLICATIONS_BYTES / Object.values(APP_SIZES).reduce((total, [appGigabytes]) => total + appGigabytes * GIGABYTE, 0);

const APPS: AppRow[] = (appsFixture as unknown as AppRow[]).map((app, index) => ({
  ...app,
  bytes: Math.round((APP_SIZES[app.name]?.[0] ?? 0.1) * GIGABYTE * APP_SCALE),
  dataBytes: Math.round((APP_SIZES[app.name]?.[1] ?? 0.1) * GIGABYTE),
  lastUsed: UNUSED_APP_NAMES.has(app.name) || index % 9 === 8 ? stamp(daysAgo(240 + index)) : stamp(daysAgo(1 + (index % 25))),
  data: [{ path: `${SUPPORT}/${app.name}`, bytes: Math.round((APP_SIZES[app.name]?.[1] ?? 0.1) * GIGABYTE) }],
}));

// ── What the visitor has done so far ──────────────────────────────────────

const state = {
  /** Gone from every list. */
  removed: new Set<string>(),
  /** Moved to the Trash since the last scan: shown in the Trash after the next one. */
  trashedSinceScan: [] as BoxDetail[],
  trashedItems: [] as BoxDetail[],
  freedBytes: 0,
  excluded: [] as string[],
  licensed: true,
  allowanceUsed: 0,
  open: new Set(["Google Chrome"]),
  snapshotsRemoved: false,
  spotlight: "unmeasured" as "unmeasured" | "large" | "rebuilt",
  lowDiskWarning: false,
  memoryWatch: true,
  memoryQuit: new Set<string>(),
  firstScanDone: false,
  scanStarted: 0,
  history: [
    {
      operationId: "op-earlier",
      timestamp: daysAgo(12).toISOString(),
      trigger: "Free up space",
      path: `${HOME}/Library/Caches/Google/Chrome`,
      bytesFreed: 3.8 * GIGABYTE,
      status: "deleted",
      regenerates: true,
      metered: false,
    },
    {
      operationId: "op-earlier",
      timestamp: daysAgo(12).toISOString(),
      trigger: "Free up space",
      path: `${HOME}/Downloads/Keynote Backup.zip`,
      bytesFreed: 1.2 * GIGABYTE,
      status: "trashed",
      regenerates: false,
      metered: false,
    },
  ],
};

// ── Views, as `views.rs` computes them ────────────────────────────────────

const here = (candidate: BoxDetail) => !state.removed.has(candidate.path);
const insideAny = (path: string, folders: string[]) => folders.some((folder) => path === folder || path.startsWith(`${folder}/`));
const sumOf = (items: { bytes: number }[]) => items.reduce((total, entry) => total + entry.bytes, 0);

/** A box, smaller by any large file removed from inside it. */
function current(box: BoxDetail): BoxDetail {
  const gone = LARGE_FILES.filter((file) => !here(file) && file.path.startsWith(`${box.path}/`));
  return gone.length ? { ...box, bytes: Math.max(0, box.bytes - sumOf(gone)) } : box;
}

const appItems = (): BoxDetail[] =>
  APPS.filter((app) => !state.removed.has(app.path)).map((app) => ({
    ...item(app.path, 0),
    name: app.name,
    bytes: app.bytes,
    isFolder: true,
    explanation: { ...explanationOf(ruleFor("/Applications/x.app")), title: "Application", verdict: "review" },
  }));

const trashBoxes = () => [...BOXES.trash, ...state.trashedItems];

function boxesIn(categoryId: string): BoxDetail[] {
  const listed = categoryId === "applications" ? appItems() : categoryId === "trash" ? trashBoxes() : BOXES[categoryId] ?? [];
  return listed.filter(here).map(current);
}

/** The category's total now: what it started with, less what has gone. */
function categoryBytes(categoryId: string): number {
  const start = CATEGORIES.find((category) => category.id === categoryId)?.bytes ?? 0;
  if (categoryId === "applications") return start - sumOf(APPS.filter((app) => state.removed.has(app.path)));
  if (categoryId === "trash") return Math.max(0, start + sumOf(state.trashedItems) - sumOf(trashBoxes().filter((box) => !here(box))));
  const listed = BOXES[categoryId] ?? [];
  const goneBoxes = sumOf(listed.filter((box) => !here(box)));
  const goneFiles = sumOf(LARGE_FILES.filter((file) => !here(file) && file.explanation.category === categoryId && listed.some((box) => here(box) && file.path.startsWith(`${box.path}/`))));
  return Math.max(0, start - goneBoxes - goneFiles);
}

function smallFiles(categoryId: string, bytes: number): BoxDetail[] {
  if (bytes < 1_000_000) return [];
  const count = Math.round(bytes / 2_400_000);
  const rule = CATEGORIES.find((category) => category.id === categoryId);
  return [
    {
      path: "",
      name: `${count.toLocaleString()} small files`,
      bytes,
      fileCount: count,
      unreadableFolders: 0,
      isFolder: false,
      explanation: { path: "", category: categoryId, title: rule?.name ?? "Files", verdict: "keep", description: "Small files, rolled up together.", why: null, apps: [] },
      leftover: false,
    },
  ];
}

const safeNow = () => SAFE.filter(here).filter((entry) => !insideAny(entry.path, state.excluded));
const blockedByOpenApp = (path: string) => state.open.has("Google Chrome") && path.includes("/Google/Chrome");
const allowanceLeft = () => (state.licensed ? null : Math.max(0, FREE_ALLOWANCE - state.allowanceUsed));
const unusedApps = () => appItems().filter((entry) => APPS.some((app) => app.path === entry.path && app.lastUsed && Date.now() - Date.parse(app.lastUsed.replace(" +0000", "Z").replace(" ", "T")) > 180 * 86_400_000));

function licenceView() {
  const leftOver = allowanceLeft();
  return {
    licensed: state.licensed,
    licenceId: state.licensed ? "DEMO-LICENSE" : null,
    issued: state.licensed ? new Date().toISOString().slice(0, 10) : null,
    allowanceBytes: FREE_ALLOWANCE,
    allowanceUsed: state.allowanceUsed,
    allowanceLeft: leftOver,
  };
}

function recommendations(): Recommendation[] {
  const fixed = (id: string) => homeFixture.recommendations.find((entry) => entry.id === id);
  const lists: [string, BoxDetail[]][] = [
    ["backups", BOXES.ios_backups],
    ["large_files", LARGE_FILES],
    ["unused_apps", unusedApps()],
    ["trash", trashBoxes()],
    ["installers", BOXES.downloads.filter((entry) => /\.(dmg|pkg|zip|iso|xip)$/i.test(entry.name))],
    ["leftovers", Object.values(BOXES).flat().filter((entry) => entry.leftover)],
  ];
  return lists
    .map(([id, items]) => {
      const shown = items.filter(here).filter((entry) => !insideAny(entry.path, state.excluded));
      const locked = !state.licensed && !FREE_SUGGESTIONS.includes(id);
      return {
        id,
        title: fixed(id)?.title ?? id,
        detail: fixed(id)?.detail ?? "",
        bytes: sumOf(shown),
        action: "review" as const,
        itemCount: shown.length,
        items: locked ? [] : shown,
        locked,
      };
    })
    .filter((entry) => entry.bytes > 0)
    .sort((first, second) => second.bytes - first.bytes);
}

function diskFree() {
  return homeFixture.freeBytes + state.freedBytes;
}

function home() {
  const safe = safeNow();
  const left = allowanceLeft();
  let spendable = left ?? Infinity;
  let freeNow = 0;
  let overLimit = 0;
  for (const entry of safe) {
    if (blockedByOpenApp(entry.path)) continue;
    if (entry.bytes <= spendable) {
      spendable -= entry.bytes;
      freeNow += entry.bytes;
    } else {
      overLimit += entry.bytes;
    }
  }
  const shrinkable = SHRINK_PATHS.map((path) => Object.values(BOXES).flat().find((entry) => entry.path === path)).filter((entry): entry is BoxDetail => entry !== undefined);
  return {
    totalBytes: homeFixture.totalBytes,
    usedBytes: homeFixture.totalBytes - diskFree(),
    freeBytes: diskFree(),
    purgeableBytes: homeFixture.purgeableBytes,
    safe,
    safeBytes: sumOf(safe),
    freeNowBytes: freeNow,
    overFreeLimitBytes: overLimit,
    recommendations: recommendations(),
    shrinkable,
    fullDiskAccess: true,
    partial: false,
  };
}

function overview() {
  const categories = CATEGORIES.map((category) => ({
    ...category,
    bytes: categoryBytes(category.id),
    safeBytes: sumOf(boxesIn(category.id).filter((box) => box.explanation.verdict === "safe")),
    systemData: SYSTEM_DATA.has(category.id),
  }))
    .filter((category) => category.bytes > 0)
    .sort((first, second) => second.bytes - first.bytes);
  const biggest = CATEGORIES.flatMap((category) => (category.id === "applications" ? [] : boxesIn(category.id)))
    .sort((first, second) => second.bytes - first.bytes)
    .slice(0, 25);
  return {
    disk: { ...overviewFixture.disk, freeBytes: diskFree(), volumes: overviewFixture.disk.volumes.map((volume) => (volume.mountPoint === "/System/Volumes/Data" ? { ...volume, usedBytes: volume.usedBytes - state.freedBytes } : volume)) },
    scannedBytes: sumOf(categories),
    unreadableFolders: 0,
    notVisibleBytes: 0,
    fullDiskAccess: true,
    categories,
    biggest,
    partial: false,
  };
}

function category(id: string) {
  const boxes = boxesIn(id).sort((first, second) => second.bytes - first.bytes);
  const bytes = categoryBytes(id);
  return { id, bytes, boxes: [...boxes, ...smallFiles(id, bytes - sumOf(boxes))], moreCount: 0, moreBytes: 0 };
}

interface TreeNode {
  children: Map<string, TreeNode>;
  bytes: number;
}

/** Where each category's small files sit in the Folders view, so its totals add up as the app's do. */
const SMALL_FILES_FOLDER: Record<string, string> = {
  photos: `${HOME}/Pictures`,
  documents: `${HOME}/Documents`,
  downloads: `${HOME}/Downloads`,
  music: `${HOME}/Music`,
  mail_messages: `${HOME}/Library/Mail`,
  icloud: `${HOME}/Library/Mobile Documents`,
  home_other: HOME,
  trash: `${HOME}/.Trash`,
  app_data: `${HOME}/Library/Application Support`,
  caches: `${HOME}/Library/Caches`,
  logs: `${HOME}/Library/Logs`,
  system_files: "/private/var/db",
};
const SMALL_FILES = "small files";

/** The folders, built from everything on the made-up Mac, with the rest rolled up as small files. */
function tree(requested: string | null) {
  const root: TreeNode = { children: new Map(), bytes: 0 };
  const everything = [...CATEGORIES.flatMap((entry) => boxesIn(entry.id)), ...LARGE_FILES.filter(here)];
  for (const entry of everything) {
    if (LARGE_FILES.includes(entry)) continue;
    let node = root;
    for (const part of entry.path.split("/").filter(Boolean)) {
      let child = node.children.get(part);
      if (!child) {
        child = { children: new Map(), bytes: 0 };
        node.children.set(part, child);
      }
      child.bytes += entry.bytes;
      node = child;
    }
  }
  for (const [categoryId, folderPath] of Object.entries(SMALL_FILES_FOLDER)) {
    const rest = categoryBytes(categoryId) - sumOf(boxesIn(categoryId));
    if (rest < 1_000_000) continue;
    let node = root;
    for (const part of [...folderPath.split("/").filter(Boolean), SMALL_FILES]) {
      let child = node.children.get(part);
      if (!child) {
        child = { children: new Map(), bytes: 0 };
        node.children.set(part, child);
      }
      child.bytes += rest;
      node = child;
    }
  }
  for (const file of LARGE_FILES.filter(here)) {
    const parts = file.path.split("/").filter(Boolean);
    let node: TreeNode | undefined = root;
    for (const part of parts.slice(0, -1)) node = node?.children.get(part);
    if (node) node.children.set(parts[parts.length - 1], { children: new Map(), bytes: file.bytes });
  }
  const wanted = (requested ?? "").split("/").filter(Boolean);
  let folder = root;
  for (const part of wanted) {
    const next = folder.children.get(part);
    if (!next) return null;
    folder = next;
  }
  const folderPath = wanted.length ? `/${wanted.join("/")}` : "";
  const size = wanted.length ? folder.bytes : sumOf([...folder.children.values()].map((child) => ({ bytes: child.bytes })));
  const children = [...folder.children.entries()]
    .map(([name, child]) => {
      if (name === SMALL_FILES) {
        const count = Math.max(1, Math.round(child.bytes / 2_400_000));
        return { name: `${count.toLocaleString()} small files`, path: "", size: child.bytes, isDir: false, fileCount: count, unreadableFolders: 0, explanation: null };
      }
      const path = `${folderPath}/${name}`;
      const rule = ruleFor(path);
      const aboutContents = rule.path.replace(/^~/, HOME) === path && rule.boxes === "children" && rule.verdict !== "keep";
      const named = CATEGORIES.find((entry) => entry.id === rule.category);
      return {
        name,
        path,
        size: child.bytes,
        isDir: child.children.size > 0,
        fileCount: Math.max(1, Math.round(child.bytes / 2_400_000)),
        unreadableFolders: 0,
        explanation: aboutContents
          ? { ...explanationOf(rule), title: named?.name ?? rule.title, description: named?.description ?? rule.description, verdict: "keep" as const, why: null }
          : explanationOf(rule),
      };
    })
    .sort((first, second) => second.size - first.size);
  return { path: folderPath || "/", size, children };
}

function growth() {
  const everything = CATEGORIES.flatMap((entry) => boxesIn(entry.id));
  const items = GROWN.map(([path, grew]) => {
    const found = everything.find((entry) => entry.path === path);
    return found && { ...found, grewBytes: grew * GIGABYTE };
  }).filter((entry) => entry !== undefined);
  return {
    since: daysAgo(9).toISOString(),
    grewBytes: items.reduce((total, entry) => total + entry.grewBytes, 0),
    itemCount: items.length,
    items: state.licensed ? items : [],
    locked: !state.licensed,
  };
}

function fixes(): Fix[] {
  const locked = !state.licensed;
  const found: Fix[] = [];
  if (!state.snapshotsRemoved) {
    found.push({
      id: "snapshots",
      title: "macOS is keeping 6 backup snapshots on this disk",
      detail: "Copies of recently changed files that macOS keeps on this disk between backups. They are counted in System Data, and macOS doesn't say how big they are.",
      bytes: null,
      action: "Remove",
      consequence: "Your files and the backups on your Time Machine disk are not touched. You lose the ability to restore the last day's versions without that disk connected.",
      needsPassword: false,
      removes: true,
      locked,
    });
  }
  if (state.spotlight === "unmeasured") {
    found.push({
      id: "spotlight-measure",
      title: "The Spotlight index hasn't been measured",
      detail: "12.4 GB of this disk can only be read by macOS. The Spotlight index, which makes search fast, may be part of it: it is normally a few GB, but on some Macs it grows to tens of GB. Reading its size needs your password.",
      bytes: null,
      action: "Measure",
      consequence: "StorageJanitor reads how big the index is. Nothing is changed or removed.",
      needsPassword: true,
      removes: false,
      locked: false,
    });
  } else if (state.spotlight === "large") {
    found.push({
      id: "spotlight",
      title: "The Spotlight index is unusually large",
      detail: "The index that makes search fast. It is normally a few GB; when it grows this big, rebuilding it usually gives most of the space back.",
      bytes: 11.6 * GIGABYTE,
      action: "Rebuild",
      consequence: "macOS erases the index and builds a new one. Search results are incomplete for an hour or more while it works. Nothing else changes.",
      needsPassword: true,
      removes: true,
      locked,
    });
  }
  found.push({
    id: "restart",
    title: "Restarting your Mac gives space back",
    detail: "Memory that macOS has written to disk because apps needed more than fits in RAM. It is cleared when the Mac restarts.",
    bytes: 4.3 * GIGABYTE,
    action: null,
    consequence: "",
    needsPassword: false,
    removes: false,
    locked: false,
  });
  return found;
}

function recordFix(trigger: string, path: string, freed: number) {
  state.history.push({
    operationId: `fix-${Date.now()}`,
    timestamp: new Date().toISOString(),
    trigger,
    path,
    bytesFreed: freed,
    status: "deleted",
    regenerates: false,
    metered: false,
  });
}

async function runFix(id: string) {
  await new Promise((resolve) => setTimeout(resolve, 900));
  if (id === "spotlight-measure") {
    state.spotlight = "large";
    return { freedBytes: 0, message: "The index is 11.6 GB, far more than the usual few GB. Rebuilding it is now offered on this screen.", logError: null };
  }
  if (id === "snapshots") {
    state.snapshotsRemoved = true;
    state.freedBytes += 6.8 * GIGABYTE;
    recordFix("Remove local snapshots", "6 of 6 local Time Machine snapshots", 6.8 * GIGABYTE);
    return { freedBytes: 6.8 * GIGABYTE, message: "Removed 6 of 6 snapshots. More space can come back over the next few minutes.", logError: null };
  }
  state.spotlight = "rebuilt";
  recordFix("Rebuild the Spotlight index", "The Spotlight search index (macOS builds a new one)", 0);
  return { freedBytes: 0, message: "macOS is rebuilding the index. The space comes back as it works; scan again later to see it.", logError: null };
}

// ── Removal, as `plan_batch` and `remove_batch` decide it ─────────────────

function known(path: string): { detail: BoxDetail; app?: AppRow; dataOf?: AppRow } | null {
  const app = APPS.find((candidate) => candidate.path === path);
  if (app) return { detail: appItems().find((entry) => entry.path === path) ?? item(path, app.bytes / GIGABYTE), app };
  const dataOf = APPS.find((candidate) => candidate.data.some((data) => data.path === path));
  if (dataOf) {
    const bytes = dataOf.data.find((data) => data.path === path)?.bytes ?? 0;
    const detail = item(path, bytes / GIGABYTE);
    return { detail: { ...detail, bytes }, dataOf };
  }
  const everything = [...Object.values(BOXES).flat(), ...LARGE_FILES, ...state.trashedItems];
  const detail = everything.find((entry) => entry.path === path);
  return detail ? { detail: current(detail) } : null;
}

const inTrash = (path: string) => path.startsWith(`${HOME}/.Trash/`);

function outermost(paths: string[]) {
  return paths.filter((path) => !paths.some((other) => path.startsWith(`${other}/`)));
}

function plan(paths: string[], alwaysTrash: boolean) {
  let spendable = allowanceLeft() ?? Infinity;
  const ordered = [...paths].sort((first, second) => Number(!APPS.some((app) => app.path === first)) - Number(!APPS.some((app) => app.path === second)));
  const planned = new Map<string, { bytes: number; disposal: "delete" | "trash"; blockedReason: string | null; runningApp: string | null; needsLicence: boolean }>();
  for (const path of ordered) {
    const found = known(path);
    const verdict = found?.dataOf ? "review" : found?.detail.leftover ? "review" : found?.detail.explanation.verdict;
    const bytes = found?.detail.bytes ?? 0;
    const safe = verdict === "safe";
    const disposal = safe && (inTrash(path) || !alwaysTrash) ? ("delete" as const) : ("trash" as const);
    let blockedReason: string | null = null;
    let runningApp: string | null = null;
    let needsLicence = false;
    if (!found || verdict === "keep") {
      blockedReason = "Marked Keep";
    } else if (found.dataOf && !paths.includes(found.dataOf.path)) {
      blockedReason = "Its app isn't being removed, so its data stays";
    } else if (blockedByOpenApp(path) || (found.app && state.open.has(found.app.name))) {
      blockedReason = "Its app is open";
      runningApp = found.app?.name ?? "Google Chrome";
    } else if (!inTrash(path) && bytes > spendable) {
      blockedReason = "Over the free limit";
      needsLicence = true;
    } else if (!inTrash(path)) {
      spendable -= bytes;
    }
    planned.set(path, { bytes, disposal, blockedReason, runningApp, needsLicence });
  }
  return paths.map((path) => ({ path, ...planned.get(path)! }));
}

async function removeItems(paths: string[], alwaysTrash: boolean) {
  const batch = outermost(paths);
  const operationId = `op-${Date.now()}`;
  const timestamp = new Date().toISOString();
  const plans = plan(batch, alwaysTrash);
  const results: { path: string; outcome: Record<string, unknown> }[] = [];
  const skipped: { path: string; reason: string }[] = [];
  let freed = 0;
  let trashed = 0;
  for (const [done, planned] of plans.entries()) {
    emit("removal-progress", { done, total: plans.length, path: planned.path });
    await new Promise((resolve) => setTimeout(resolve, 260));
    if (planned.blockedReason) {
      skipped.push({ path: planned.path, reason: planned.blockedReason });
      continue;
    }
    const found = known(planned.path);
    state.removed.add(planned.path);
    if (planned.disposal === "delete") {
      freed += planned.bytes;
      results.push({ path: planned.path, outcome: { status: "deleted", bytesFreed: planned.bytes } });
    } else {
      trashed += planned.bytes;
      results.push({ path: planned.path, outcome: { status: "trashed", bytes: planned.bytes } });
      if (found) {
        const name = planned.path.split("/").pop() ?? "item";
        state.trashedSinceScan.push({ ...item(`${HOME}/.Trash/${name}`, planned.bytes / GIGABYTE), name, bytes: planned.bytes });
      }
    }
    const metered = !state.licensed && !inTrash(planned.path);
    if (metered) state.allowanceUsed += planned.bytes;
    state.history.push({
      operationId,
      timestamp,
      trigger: "Free up space",
      path: planned.path,
      bytesFreed: planned.bytes,
      status: planned.disposal === "delete" ? "deleted" : "trashed",
      regenerates: planned.disposal === "delete",
      metered,
    });
  }
  state.freedBytes += freed;
  return { results, freedBytes: freed, trashedBytes: trashed, logError: null, skipped };
}

// ── The memory screen ─────────────────────────────────────────────────────

function memoryNow() {
  const wobble = 1 + Math.sin(Date.now() / 9000) * 0.02;
  const apps: [string, number, boolean][] = [
    ["Google Chrome", 3.4, true],
    ["Photos", 1.9, true],
    ["Slack", 1.2, true],
    ["Spotify", 0.8, true],
    ["Mail", 0.6, true],
    ["Notes", 0.3, true],
  ];
  return {
    pressure: 1,
    freePercent: 64,
    swapUsed: 1.4 * GIGABYTE,
    apps: apps
      .filter(([name]) => !state.memoryQuit.has(name))
      .map(([name, gigabytes, canQuit]) => ({ name, bytes: Math.round(gigabytes * wobble * GIGABYTE), canQuit })),
  };
}

function memoryHistory() {
  const seconds = (date: Date) => Math.floor(date.getTime() / 1000);
  return {
    alerts: [[seconds(daysAgo(3)), "Google Chrome is growing fast: It grew 8.0 GB in the last few minutes and now uses 11.6 GB. Save your work before it slows your Mac. In Chrome, Window > Task Manager shows which tab."]],
    restarts: [
      {
        time: seconds(daysAgo(3)),
        pressure: 4,
        freePercent: 3,
        swapUsed: 14.2 * GIGABYTE,
        swapTotal: 15 * GIGABYTE,
        apps: [
          { name: "Google Chrome", bytes: 13.1 * GIGABYTE, grew: 9.4 * GIGABYTE },
          { name: "Photos", bytes: 2.4 * GIGABYTE, grew: 0.1 * GIGABYTE },
          { name: "Slack", bytes: 0.8 * GIGABYTE, grew: null },
        ],
      },
    ],
  };
}

// ── The command table ─────────────────────────────────────────────────────

const listeners = new Map<number, (event: { event: string; id: number; payload: unknown }) => void>();
let nextCallback = 1;

function emit(event: string, payload: unknown) {
  for (const [id, listener] of listeners) listener({ event, id, payload });
}

async function handle(command: string, args: Args): Promise<unknown> {
  switch (command) {
    case "start_scan": {
      // The page opens on results; "Scan again" shows the scanning screen, as the app does.
      if (state.firstScanDone) {
        state.scanStarted = Date.now();
        await new Promise((resolve) => setTimeout(resolve, SCAN_MILLISECONDS));
        state.trashedItems.push(...state.trashedSinceScan);
        state.trashedSinceScan = [];
      }
      state.firstScanDone = true;
      return { sizeBytes: overviewFixture.scannedBytes, fileCount: 1_184_302, unreadableFolders: 0, cancelled: false };
    }
    case "cancel_scan":
      return null;
    case "scan_progress": {
      const share = Math.min((Date.now() - state.scanStarted) / SCAN_MILLISECONDS, 1);
      const found: [string, number][] = [
        ["Pictures", 51e9],
        ["Documents", 28.6e9],
        ["Applications", 21.4e9],
        ["Library", 48e9],
        ["Downloads", 7.4e9],
      ];
      const areas = ["Applications", "Documents", "Pictures", "Library", "Downloads", "Music"];
      return {
        files: Math.round(1_184_302 * share),
        bytes: overviewFixture.scannedBytes * share,
        current: areas[Math.min(Math.floor(share * areas.length), areas.length - 1)],
        found: found.slice(0, Math.floor(share * found.length)).sort((first, second) => second[1] - first[1]),
      };
    }
    case "get_disk":
      return overview().disk;
    case "get_home":
      return home();
    case "get_overview":
      return overview();
    case "get_category":
      return category(String(args?.id));
    case "get_tree":
      return tree((args?.path as string | null) ?? null);
    case "get_apps":
      return APPS.filter((app) => !state.removed.has(app.path)).sort((first, second) => second.bytes + second.dataBytes - first.bytes - first.dataBytes);
    case "get_app_icon":
      return null;
    case "quit_app":
      await new Promise((resolve) => setTimeout(resolve, 300));
      state.open.delete(String(args?.name));
      state.memoryQuit.add(String(args?.name));
      return null;
    case "get_history":
      return [...state.history].reverse();
    case "get_access":
      return true;
    case "get_fixes":
      return fixes();
    case "run_fix":
      return runFix(String(args?.id));
    case "get_growth":
      return growth();
    case "get_exclusions":
      return state.excluded;
    case "set_excluded": {
      const path = String(args?.path);
      state.excluded = state.excluded.filter((folder) => folder !== path);
      if (args?.excluded === true) state.excluded.push(path);
      return state.excluded;
    }
    case "get_low_disk_warning":
      return state.lowDiskWarning;
    case "set_low_disk_warning":
      state.lowDiskWarning = args?.enabled === true;
      return state.lowDiskWarning;
    case "get_memory_watch":
      return { enabled: state.memoryWatch, running: state.memoryWatch };
    case "set_memory_watch":
      state.memoryWatch = args?.enabled === true;
      return { enabled: state.memoryWatch, running: state.memoryWatch };
    case "get_memory_now":
      return memoryNow();
    case "get_memory_history":
      return memoryHistory();
    case "get_licence":
      return licenceView();
    case "activate_licence":
      if (String(args?.key).trim().length < 20) throw "That doesn't look like a license key. Paste the whole key, with nothing added.";
      state.licensed = true;
      return licenceView();
    case "remove_licence":
      state.licensed = false;
      return licenceView();
    case "open_purchase_page":
      window.open("/pricing/", "_blank", "noopener");
      return null;
    case "open_full_disk_access_settings":
      return null;
    case "reveal_in_finder":
      throw NOT_IN_DEMO;
    case "preview_removal":
      return plan(outermost((args?.paths as string[]) ?? []), args?.alwaysTrash === true);
    case "remove_items":
      return removeItems((args?.paths as string[]) ?? [], args?.alwaysTrash === true);
    case "plugin:path|resolve_directory":
      return HOME;
    case "plugin:app|version":
      return "1.0.0";
    case "plugin:updater|check":
      return null;
    case "plugin:event|listen":
      return args?.handler;
    case "plugin:event|unlisten":
      listeners.delete(args?.eventId as number);
      return null;
    default:
      return null;
  }
}

// The Tauri API reads these two globals; here they lead to the table above instead of a native backend.
const tauriWindow = window as unknown as { __TAURI_INTERNALS__: unknown; __TAURI_EVENT_PLUGIN_INTERNALS__: unknown };
tauriWindow.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: (_event: string, id: number) => listeners.delete(id) };
tauriWindow.__TAURI_INTERNALS__ = {
  invoke: (command: string, args: Args) => handle(command, args),
  transformCallback: (callback: (event: { event: string; id: number; payload: unknown }) => void) => {
    const id = nextCallback++;
    listeners.set(id, callback);
    return id;
  },
  metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
};

// The demo opens on the results, like an app that has already been through its welcome.
try {
  localStorage.setItem("storage-janitor.welcomed", "yes");
} catch {
  // Storage is unavailable: it starts at the welcome screen instead, which works the same.
}

// Inside the home page, a sheet opens in the middle of the demo, which may be scrolled partly out of view.
const openSheet = HTMLDialogElement.prototype.showModal;
HTMLDialogElement.prototype.showModal = function showSheetInView(this: HTMLDialogElement) {
  openSheet.call(this);
  window.frameElement?.scrollIntoView({ block: "center" });
};

// Opened on its own page there is no caption around it, so it says what it is.
if (window.top === window) {
  const note = document.createElement("a");
  note.href = "/";
  note.textContent = "Demo with made-up data · nothing on your Mac is read";
  note.style.cssText =
    "position:fixed;left:50%;top:14px;transform:translateX(-50%);z-index:9999;padding:6px 12px;border-radius:999px;background:#0b3b2c;color:#fff;font:500 12px/1.3 -apple-system,system-ui,sans-serif;text-decoration:none;box-shadow:0 2px 10px rgb(0 0 0 / 30%)";
  window.addEventListener("DOMContentLoaded", () => document.body.append(note));
  if (document.readyState !== "loading") document.body.append(note);
}

export {};
