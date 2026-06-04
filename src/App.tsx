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

interface PendingClean {
  title: string;
  note: string;
  items: { label: string; bytes: number }[];
  total: number;
  affectedIds: string[];
  run: () => Promise<void>;
}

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

function splitSize(bytes: number): [string, string] {
  const [value, unit] = formatBytes(bytes).split(" ");
  return [value, unit];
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

function App() {
  const [groups, setGroups] = useState<AppGroup[]>([]);
  const [history, setHistory] = useState<AuditEntry[]>([]);
  const [busy, setBusy] = useState(false);
  const [loaded, setLoaded] = useState(false);
  const [pending, setPending] = useState<PendingClean | null>(null);
  const [update, setUpdate] = useState<Update | null>(null);
  const [updating, setUpdating] = useState(false);

  // Full disk scan — slow (walks every cache). Used on load and manual rescan.
  async function scan() {
    const [nextGroups, nextHistory] = await Promise.all([
      invoke<AppGroup[]>("get_groups"),
      invoke<AuditEntry[]>("get_history"),
    ]);
    setGroups(nextGroups);
    setHistory(nextHistory);
    setLoaded(true);
  }

  // Cheap — just re-reads the small history file.
  async function loadHistory() {
    setHistory(await invoke<AuditEntry[]>("get_history"));
  }

  // Check for a newer published release on launch (silent if none / offline).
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

  async function cleanAll() {
    const targets = groups.filter((group) => group.cacheBytes > 0);
    if (targets.length === 0) return;
    const total = targets.reduce((sum, group) => sum + group.cacheBytes, 0);
    setPending({
      title: "Clean all safe caches",
      note: `Permanently deletes caches for ${targets.length} apps. They regenerate on next use.`,
      items: targets.map((group) => ({
        label: group.displayName,
        bytes: group.cacheBytes,
      })),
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
      // Optimistically zero the cleaned caches instead of re-scanning the whole
      // disk (the delete already removed them); just re-read the history file.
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

  const totalReclaimable = groups.reduce(
    (sum, group) => sum + group.cacheBytes,
    0,
  );
  const [heroValue, heroUnit] = splitSize(totalReclaimable);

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
          <span className="loading-hint">
            reading caches across your home folder
          </span>
        </div>
      </div>
    );
  }

  return (
    <div className="app">
      <header className="titlebar" data-tauri-drag-region>
        <button
          className="rescan"
          disabled={busy}
          onClick={() => {
            setLoaded(false);
            scan();
          }}
        >
          Rescan
        </button>
        <span className="wordmark">
          Storage<b>Janitor</b>
        </span>
      </header>

      {update && (
        <div className="update-banner">
          <span className="update-text">
            A new version is available — <b>v{update.version}</b>
          </span>
          <button
            className="update-install"
            onClick={installUpdate}
            disabled={updating}
          >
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
        <section className="hero">
          <div className="hero-eyebrow">Reclaimable space</div>
          <div className="hero-number">
            {heroValue}
            <span className="unit">{heroUnit}</span>
          </div>
          <p className="hero-sub">
            across <b>{groups.length}</b> apps · safe to delete, regenerates on demand
          </p>
          <button
            className="clean-all"
            disabled={busy || totalReclaimable === 0}
            onClick={cleanAll}
          >
            {busy ? "Cleaning…" : `Clean all safe caches`}
          </button>
        </section>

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
              <div
                className="app-row"
                key={group.id}
                style={{ animationDelay: `${index * 45}ms` }}
              >
                <div>
                  <div className="app-name">{group.displayName}</div>
                  {group.regenerates && (
                    <span className="app-regen">regenerates</span>
                  )}
                </div>

                <div className="bar">
                  {group.cacheBytes > 0 && (
                    <div className="bar-cache" style={{ width: `${cachePct}%` }} />
                  )}
                  {group.dataBytes > 0 && (
                    <div
                      className="bar-data"
                      style={{ width: `${100 - cachePct}%` }}
                    />
                  )}
                </div>

                <div className="sizes">
                  <div className="size-cache">{formatBytes(group.cacheBytes)}</div>
                  {group.dataBytes > 0 && (
                    <div className="size-data">
                      {formatBytes(group.dataBytes)} kept
                    </div>
                  )}
                </div>

                <button
                  className="clean-btn"
                  disabled={busy || group.cacheBytes === 0}
                  onClick={() => clean(group)}
                >
                  Clean
                </button>
              </div>
            );
          })}
        </div>

        <section className="history">
          <div className="section-label">History</div>
          {history.length === 0 ? (
            <p className="history-empty">No deletions yet.</p>
          ) : (
            <ul className="history-list">
              {history.map((entry, index) => (
                <li className="history-item" key={index}>
                  <span className="history-time">{formatTime(entry.timestamp)}</span>
                  <span className="history-freed">
                    {formatBytes(entry.bytesFreed)}
                  </span>
                  <span className="history-path">{entry.path}</span>
                </li>
              ))}
            </ul>
          )}
        </section>
      </div>

      {pending && (
        <div
          className="modal-backdrop"
          onClick={() => !busy && setPending(null)}
        >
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
              <button
                className="btn-ghost"
                disabled={busy}
                onClick={() => setPending(null)}
              >
                Cancel
              </button>
              <button
                className="btn-primary"
                disabled={busy}
                onClick={confirmPending}
              >
                {busy ? "Cleaning…" : "Delete & reclaim"}
              </button>
            </div>
          </div>
        </div>
      )}
    </div>
  );
}

export default App;
