import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import "./App.css";

interface AppGroup {
  id: string;
  displayName: string;
  cacheBytes: number;
  dataBytes: number;
  regenerates: boolean;
}

interface CleanPlanItem {
  path: string;
  estimatedBytes: number;
}

interface AuditEntry {
  timestamp: string;
  path: string;
  bytesFreed: number;
  status: string;
}

interface DiskUsage {
  totalBytes: number;
  usedBytes: number;
  freeBytes: number;
}

interface ChildEntry {
  name: string;
  path: string;
  size: number;
  isDir: boolean;
}

interface TreeListing {
  path: string;
  children: ChildEntry[];
}

interface PendingClean {
  title: string;
  note: string;
  items: { label: string; bytes: number }[];
  total: number;
  affectedIds: string[];
  run: () => Promise<void>;
}

type Tab = "overview" | "cleanup" | "explore" | "history";

// ── helpers ──────────────────────────────────────────────────────────
function formatBytes(bytes: number): string {
  if (bytes <= 0) return "0 B";
  const units = ["B", "KB", "MB", "GB", "TB"];
  const exponent = Math.min(
    Math.floor(Math.log(bytes) / Math.log(1024)),
    units.length - 1,
  );
  const value = bytes / Math.pow(1024, exponent);
  const decimals = value >= 10 || exponent === 0 ? 0 : 1;
  return `${value.toFixed(decimals)} ${units[exponent]}`;
}

function formatTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

interface TreeRect {
  x: number;
  y: number;
  w: number;
  h: number;
}
interface Placed {
  x: number;
  y: number;
  w: number;
  h: number;
  item: ChildEntry;
}

// Squarified treemap (Bruls et al.) — tiles `bounds` with rects whose areas are
// proportional to each item's size, preferring near-square aspect ratios.
function squarify(items: ChildEntry[], bounds: TreeRect): Placed[] {
  const placed: Placed[] = [];
  const positive = items.filter((entry) => entry.size > 0);
  const total = positive.reduce((sum, entry) => sum + entry.size, 0);
  if (total <= 0) return placed;

  let { x, y, w, h } = bounds;
  const scale = (w * h) / total;
  const queue = positive
    .map((entry) => ({ area: entry.size * scale, item: entry }))
    .sort((left, right) => right.area - left.area);

  const worst = (rowItems: { area: number }[], side: number): number => {
    if (!rowItems.length) return Infinity;
    const areas = rowItems.map((entry) => entry.area);
    const sum = areas.reduce((acc, area) => acc + area, 0);
    const max = Math.max(...areas);
    const min = Math.min(...areas);
    return Math.max((side * side * max) / (sum * sum), (sum * sum) / (side * side * min));
  };

  const layoutRow = (rowItems: { area: number; item: ChildEntry }[]) => {
    const sum = rowItems.reduce((acc, entry) => acc + entry.area, 0);
    if (w >= h) {
      const colWidth = sum / h;
      let cursor = y;
      for (const entry of rowItems) {
        const tileHeight = entry.area / colWidth;
        placed.push({ x, y: cursor, w: colWidth, h: tileHeight, item: entry.item });
        cursor += tileHeight;
      }
      x += colWidth;
      w -= colWidth;
    } else {
      const rowHeight = sum / w;
      let cursor = x;
      for (const entry of rowItems) {
        const tileWidth = entry.area / rowHeight;
        placed.push({ x: cursor, y, w: tileWidth, h: rowHeight, item: entry.item });
        cursor += tileWidth;
      }
      y += rowHeight;
      h -= rowHeight;
    }
  };

  let row: { area: number; item: ChildEntry }[] = [];
  for (const cell of queue) {
    const side = Math.min(w, h);
    if (!row.length || worst([...row, cell], side) <= worst(row, side)) {
      row.push(cell);
    } else {
      layoutRow(row);
      row = [cell];
    }
  }
  if (row.length) layoutRow(row);
  return placed;
}

// Collapse the long tail of small dirs into one "Other (N)" tile so a few huge
// folders don't fray the map into unreadable slivers.
function groupLongTail(children: ChildEntry[]): ChildEntry[] {
  const total = children.reduce((sum, child) => sum + child.size, 0);
  if (total <= 0) return children;
  const threshold = total * 0.015; // tiles below 1.5% of the parent
  const big = children.filter((child) => child.size >= threshold);
  const small = children.filter((child) => child.size < threshold);
  if (small.length <= 1) return children; // not worth a bucket
  const otherSize = small.reduce((sum, child) => sum + child.size, 0);
  return [
    ...big,
    {
      name: `Other (${small.length} items)`,
      path: "", // empty path → not drillable
      size: otherSize,
      isDir: false,
    },
  ];
}

// Virtual layout space (16:9) the treemap container mirrors via aspect-ratio.
const TREE_W = 1600;
const TREE_H = 900;

function App() {
  const [tab, setTab] = useState<Tab>("overview");
  const [groups, setGroups] = useState<AppGroup[]>([]);
  const [history, setHistory] = useState<AuditEntry[]>([]);
  const [disk, setDisk] = useState<DiskUsage | null>(null);
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState<PendingClean | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);
  const [updating, setUpdating] = useState(false);

  // Explore tab state
  const [treeRoot, setTreeRoot] = useState("");
  const [homeRoot, setHomeRoot] = useState("");
  const [treeChildren, setTreeChildren] = useState<ChildEntry[]>([]);
  const [treeLoading, setTreeLoading] = useState(false);

  async function scan() {
    const [nextGroups, nextHistory, nextDisk] = await Promise.all([
      invoke<AppGroup[]>("get_groups"),
      invoke<AuditEntry[]>("get_history"),
      invoke<DiskUsage>("get_disk"),
    ]);
    setGroups(nextGroups);
    setHistory(nextHistory);
    setDisk(nextDisk);
    setLoaded(true);
  }

  async function loadHistory() {
    setHistory(await invoke<AuditEntry[]>("get_history"));
  }

  async function loadTree(path?: string) {
    setTreeLoading(true);
    try {
      const listing = await invoke<TreeListing>("get_tree", { path: path ?? null });
      setTreeRoot(listing.path);
      setTreeChildren(listing.children);
      if (!homeRoot) setHomeRoot(listing.path);
    } finally {
      setTreeLoading(false);
    }
  }

  async function checkForUpdates() {
    try {
      const available = await check();
      if (available) setUpdate(available);
    } catch (updateError) {
      console.error("Update check failed:", updateError);
    }
  }

  async function installUpdate() {
    if (!update || updating) return;
    setUpdating(true);
    try {
      await update.downloadAndInstall();
      await relaunch();
    } catch (installError) {
      console.error("Update install failed:", installError);
      setUpdating(false);
    }
  }

  useEffect(() => {
    scan();
    checkForUpdates();
  }, []);

  // Lazily scan the home tree the first time Explore opens.
  useEffect(() => {
    if (tab === "explore" && !treeChildren.length && !treeLoading) {
      loadTree();
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [tab]);

  async function clean(group: AppGroup) {
    const plan = await invoke<CleanPlanItem[]>("plan_app", { appId: group.id });
    if (plan.length === 0) return;
    const total = plan.reduce((sum, item) => sum + item.estimatedBytes, 0);
    setPending({
      title: `Clean ${group.displayName}`,
      note: "Permanently deletes these cache paths. They regenerate on next use.",
      items: plan.map((item) => ({ label: item.path, bytes: item.estimatedBytes })),
      total,
      affectedIds: [group.id],
      run: async () => {
        await invoke("clean_app", { appId: group.id });
      },
    });
  }

  function cleanAll() {
    const targets = groups.filter((group) => group.cacheBytes > 0);
    if (targets.length === 0) return;
    const total = targets.reduce((sum, group) => sum + group.cacheBytes, 0);
    setPending({
      title: "Clean all safe caches",
      note: `Permanently deletes caches for ${targets.length} apps. They regenerate on next use.`,
      items: targets.map((group) => ({ label: group.displayName, bytes: group.cacheBytes })),
      total,
      affectedIds: targets.map((group) => group.id),
      run: async () => {
        for (const group of targets) {
          await invoke("clean_app", { appId: group.id });
        }
      },
    });
  }

  async function confirmPending() {
    if (!pending) return;
    const cleanedIds = new Set(pending.affectedIds);
    setBusy(true);
    try {
      await pending.run();
      setGroups((previous) =>
        previous.map((group) =>
          cleanedIds.has(group.id) ? { ...group, cacheBytes: 0 } : group,
        ),
      );
      await loadHistory();
    } finally {
      setBusy(false);
      setPending(null);
    }
  }

  const totalReclaimable = groups.reduce((sum, group) => sum + group.cacheBytes, 0);

  if (!loaded) {
    return (
      <div className="app">
        <header className="titlebar" data-tauri-drag-region>
          <span className="wordmark">
            Storage<b>Janitor</b>
          </span>
        </header>
        <div className="loading">
          <div className="spinner" />
          <p>Scanning your disk…</p>
          <span className="loading-hint">reading caches across your home folder</span>
        </div>
      </div>
    );
  }

  const tabs: { id: Tab; label: string }[] = [
    { id: "overview", label: "Overview" },
    { id: "cleanup", label: "Cleanup" },
    { id: "explore", label: "Explore" },
    { id: "history", label: "History" },
  ];

  return (
    <div className="app">
      <header className="titlebar" data-tauri-drag-region>
        <nav className="tabs">
          {tabs.map((entry) => (
            <button
              key={entry.id}
              className={`tab${tab === entry.id ? " active" : ""}`}
              onClick={() => setTab(entry.id)}
            >
              {entry.label}
            </button>
          ))}
        </nav>
        <div className="titlebar-actions">
          <button
            className="rescan"
            disabled={busy}
            onClick={() => {
              setLoaded(false);
              setTreeChildren([]);
              setHomeRoot("");
              scan();
            }}
          >
            Rescan
          </button>
          <span className="wordmark">
            Storage<b>Janitor</b>
          </span>
        </div>
      </header>

      {update && (
        <div className="update-banner">
          <span className="update-text">
            A new version is available — <b>v{update.version}</b>
          </span>
          <button className="update-install" onClick={installUpdate} disabled={updating}>
            {updating ? "Installing…" : "Install & Restart"}
          </button>
          <button
            className="update-dismiss"
            onClick={() => setUpdate(null)}
            disabled={updating}
            aria-label="Dismiss update"
          >
            ✕
          </button>
        </div>
      )}

      <div className="content">
        {tab === "overview" && (
          <Overview disk={disk} reclaimable={totalReclaimable} groups={groups} />
        )}

        {tab === "cleanup" && (
          <Cleanup
            groups={groups}
            busy={busy}
            reclaimable={totalReclaimable}
            onClean={clean}
            onCleanAll={cleanAll}
          />
        )}

        {tab === "explore" && (
          <Explore
            root={treeRoot}
            homeRoot={homeRoot}
            children={treeChildren}
            loading={treeLoading}
            onDrill={(path) => loadTree(path)}
          />
        )}

        {tab === "history" && <History history={history} />}
      </div>

      {pending && (
        <div className="modal-backdrop" onClick={() => !busy && setPending(null)}>
          <div className="modal" onClick={(event) => event.stopPropagation()}>
            <div className="modal-title">{pending.title}</div>
            <div className="modal-note">{pending.note}</div>
            <div className="modal-list">
              {pending.items.map((item, index) => (
                <div className="modal-row" key={index}>
                  <span className="modal-path">{item.label}</span>
                  <span className="modal-size">{formatBytes(item.bytes)}</span>
                </div>
              ))}
            </div>
            <div className="modal-total">
              <span>Frees</span>
              <span>{formatBytes(pending.total)}</span>
            </div>
            <div className="modal-actions">
              <button className="btn-ghost" disabled={busy} onClick={() => setPending(null)}>
                Cancel
              </button>
              <button className="btn-primary" disabled={busy} onClick={confirmPending}>
                {busy ? "Cleaning…" : "Delete & reclaim"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

// ── Overview ─────────────────────────────────────────────────────────
function Overview({
  disk,
  reclaimable,
  groups,
}: {
  disk: DiskUsage | null;
  reclaimable: number;
  groups: AppGroup[];
}) {
  const total = disk?.totalBytes ?? 0;
  const used = disk?.usedBytes ?? 0;
  const free = disk?.freeBytes ?? 0;
  const reclaimableShown = Math.min(reclaimable, used);
  const otherUsed = Math.max(0, used - reclaimableShown);
  const usedPct = total > 0 ? Math.round((used / total) * 100) : 0;

  const reclaimDeg = total > 0 ? (reclaimableShown / total) * 360 : 0;
  const usedDeg = total > 0 ? (used / total) * 360 : 0;
  const donutStyle = {
    background: `conic-gradient(var(--accent) 0deg ${reclaimDeg}deg, #5b6472 ${reclaimDeg}deg ${usedDeg}deg, rgba(255,255,255,0.07) ${usedDeg}deg 360deg)`,
  };

  const topApps = [...groups]
    .filter((group) => group.cacheBytes > 0)
    .slice(0, 5);
  const maxCache = topApps.reduce((max, group) => Math.max(max, group.cacheBytes), 1);

  return (
    <div className="overview">
      <div className="overview-top">
        <div className="donut-wrap">
          <div className="donut" style={donutStyle}>
            <div className="donut-hole">
              <span className="donut-pct">{usedPct}%</span>
              <span className="donut-sub">used</span>
            </div>
          </div>
          <div className="donut-legend">
            <span className="legend-item">
              <i className="sw sw-cache" /> {formatBytes(reclaimableShown)} reclaimable
            </span>
            <span className="legend-item">
              <i className="sw sw-used" /> {formatBytes(otherUsed)} other used
            </span>
            <span className="legend-item">
              <i className="sw sw-free" /> {formatBytes(free)} free
            </span>
          </div>
        </div>

        <div className="stat-cards">
          <div className="stat-card accent">
            <span className="stat-val">{formatBytes(reclaimable)}</span>
            <span className="stat-label">Reclaimable</span>
          </div>
          <div className="stat-card">
            <span className="stat-val">{formatBytes(used)}</span>
            <span className="stat-label">Used</span>
          </div>
          <div className="stat-card">
            <span className="stat-val">{formatBytes(free)}</span>
            <span className="stat-label">Free</span>
          </div>
          <div className="stat-card">
            <span className="stat-val">{formatBytes(total)}</span>
            <span className="stat-label">Disk</span>
          </div>
        </div>
      </div>

      <div className="section-label">Top reclaimable</div>
      <div className="hog-list">
        {topApps.length === 0 ? (
          <p className="history-empty">Nothing reclaimable right now.</p>
        ) : (
          topApps.map((group) => (
            <div className="hog-row" key={group.id}>
              <span className="hog-name">{group.displayName}</span>
              <span className="hog-bar">
                <span
                  className="hog-fill"
                  style={{ width: `${(group.cacheBytes / maxCache) * 100}%` }}
                />
              </span>
              <span className="hog-size">{formatBytes(group.cacheBytes)}</span>
            </div>
          ))
        )}
      </div>
    </div>
  );
}

// ── Cleanup ──────────────────────────────────────────────────────────
function Cleanup({
  groups,
  busy,
  reclaimable,
  onClean,
  onCleanAll,
}: {
  groups: AppGroup[];
  busy: boolean;
  reclaimable: number;
  onClean: (group: AppGroup) => void;
  onCleanAll: () => void;
}) {
  return (
    <div className="cleanup">
      <div className="cleanup-head">
        <div>
          <div className="cleanup-total">{formatBytes(reclaimable)}</div>
          <div className="cleanup-sub">reclaimable across {groups.length} apps</div>
        </div>
        <button
          className="clean-all"
          disabled={busy || reclaimable === 0}
          onClick={onCleanAll}
        >
          {busy ? "Cleaning…" : "Clean all safe caches"}
        </button>
      </div>

      <div className="list-head">
        <span className="list-title">By app</span>
        <span className="legend">
          <span className="legend-item">
            <i className="sw sw-cache" /> reclaimable cache
          </span>
          <span className="legend-item">
            <i className="sw sw-data" /> app data kept
          </span>
        </span>
      </div>
      <div className="app-list">
        {groups.map((group, index) => {
          const total = group.cacheBytes + group.dataBytes;
          const cachePct = total > 0 ? (group.cacheBytes / total) * 100 : 0;
          return (
            <div className="app-row" key={group.id} style={{ animationDelay: `${index * 45}ms` }}>
              <div>
                <div className="app-name">{group.displayName}</div>
                {group.regenerates && <span className="app-regen">regenerates</span>}
              </div>
              <div className="bar">
                {group.cacheBytes > 0 && (
                  <div className="bar-cache" style={{ width: `${cachePct}%` }} />
                )}
                {group.dataBytes > 0 && (
                  <div className="bar-data" style={{ width: `${100 - cachePct}%` }} />
                )}
              </div>
              <div className="sizes">
                <div className="size-cache">{formatBytes(group.cacheBytes)}</div>
                {group.dataBytes > 0 && (
                  <div className="size-data">{formatBytes(group.dataBytes)} kept</div>
                )}
              </div>
              <button
                className="clean-btn"
                disabled={busy || group.cacheBytes === 0}
                onClick={() => onClean(group)}
              >
                Clean
              </button>
            </div>
          );
        })}
      </div>
    </div>
  );
}

// ── Explore (treemap) ──────────────────────────────────────────────────
function Explore({
  root,
  homeRoot,
  children,
  loading,
  onDrill,
}: {
  root: string;
  homeRoot: string;
  children: ChildEntry[];
  loading: boolean;
  onDrill: (path: string) => void;
}) {
  const cells = squarify(groupLongTail(children), { x: 0, y: 0, w: TREE_W, h: TREE_H });
  const atHome = !homeRoot || root === homeRoot;
  const parent = root.includes("/") ? root.slice(0, root.lastIndexOf("/")) : root;
  const here = root.split("/").pop() || root;

  return (
    <div className="explore">
      <div className="breadcrumb">
        <button className="up-btn" disabled={loading || atHome} onClick={() => onDrill(parent)}>
          ↑ Up
        </button>
        <span className="crumb-path">{here}</span>
      </div>

      {loading ? (
        <div className="treemap-loading">
          <div className="spinner" />
          <span>Scanning {here}…</span>
        </div>
      ) : cells.length === 0 ? (
        <p className="history-empty">Nothing to show here.</p>
      ) : (
        <div className="treemap">
          {cells.map((cell) => {
            const wide = cell.w / TREE_W > 0.08;
            const tall = cell.h / TREE_H > 0.08;
            const showLabel = wide && tall;
            return (
              <div
                key={cell.item.path || cell.item.name}
                className={`cell${cell.item.isDir ? " dir" : ""}`}
                style={{
                  left: `${(cell.x / TREE_W) * 100}%`,
                  top: `${(cell.y / TREE_H) * 100}%`,
                  width: `${(cell.w / TREE_W) * 100}%`,
                  height: `${(cell.h / TREE_H) * 100}%`,
                }}
                onClick={cell.item.isDir ? () => onDrill(cell.item.path) : undefined}
                title={`${cell.item.name} — ${formatBytes(cell.item.size)}`}
              >
                {showLabel && (
                  <>
                    <span className="cell-name">{cell.item.name}</span>
                    <span className="cell-size">{formatBytes(cell.item.size)}</span>
                  </>
                )}
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}

// ── History ────────────────────────────────────────────────────────────
function History({ history }: { history: AuditEntry[] }) {
  return (
    <div className="history">
      <div className="section-label">Deletion history</div>
      {history.length === 0 ? (
        <p className="history-empty">No deletions yet.</p>
      ) : (
        <ul className="history-list">
          {history.map((entry, index) => (
            <li className="history-item" key={index}>
              <span className="history-time">{formatTime(entry.timestamp)}</span>
              <span className="history-freed">{formatBytes(entry.bytesFreed)}</span>
              <span className="history-path">{entry.path}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

export default App;
