import { windowsPC } from "../platform";
import { useEffect, useState } from "react";
import { AppWindow } from "lucide-react";
import { api, type AppRow, type BoxDetail } from "../api";
import { barWidth, formatBytes, formatCount } from "../format";

type Sort = "size" | "lastUsed" | "name";

/** What a data folder of an app holds, from where it lives in the Library. */
function dataKind(path: string): string {
  if (path.includes("/Library/Caches/")) return "cache";
  if (path.includes("/Library/Logs/")) return "logs";
  if (path.includes("/Library/Containers/") || path.includes("/Library/Group Containers/")) return "container";
  if (path.includes("/Library/Application Support/")) return "settings and files";
  return "data";
}

/** An app plus its data as selection items, each named after the app (removal decides the rest server-side). */
export function appSelection(app: AppRow): BoxDetail[] {
  const item = (path: string, bytes: number, title: string): BoxDetail => ({
    path,
    name: app.name,
    bytes,
    fileCount: 0,
    unreadableFolders: 0,
    isFolder: true,
    explanation: { path, category: "applications", title, verdict: "review", description: "", apps: [] },
    leftover: false,
  });
  return [
    item(app.path, app.bytes, app.name),
    ...app.data.map((data) => item(data.path, data.bytes, `${app.name} · its ${dataKind(data.path)}`)),
  ];
}

function lastOpened(date: string | null): string {
  if (!date) return "Last opened: unknown";
  const opened = new Date(date.replace(" +0000", "Z").replace(" ", "T"));
  if (Number.isNaN(opened.getTime())) return "";
  const days = Math.floor((Date.now() - opened.getTime()) / 86_400_000);
  if (days < 1) return "Opened today";
  if (days < 2) return "Opened yesterday";
  if (days < 30) return `Opened ${days} days ago`;
  if (days < 365) return `Opened ${formatCount(Math.round(days / 30), "month")} ago`;
  return `Opened over a year ago`;
}

function AppIcon({ path }: { path: string }) {
  const [icon, setIcon] = useState<string | null>(null);
  useEffect(() => {
    let active = true;
    api.appIcon(path).then((loaded) => active && setIcon(loaded)).catch(() => undefined);
    return () => {
      active = false;
    };
  }, [path]);
  return icon ? (
    <img className="app-icon" src={icon} alt="" />
  ) : (
    <span className="app-icon placeholder" aria-hidden="true">
      <AppWindow size={20} />
    </span>
  );
}

/** Installed apps with what each really takes (the app plus its data), and when it was last used. */
export function AppsScreen({
  apps,
  selection,
  onToggleApp,
  onToggleData,
}: {
  apps: AppRow[] | null;
  selection: Map<string, BoxDetail>;
  onToggleApp: (app: AppRow) => void;
  /** Keeps or removes the data of an app that is ticked. */
  onToggleData: (app: AppRow) => void;
}) {
  const [sort, setSort] = useState<Sort>("size");
  const [settingsError, setSettingsError] = useState<string | null>(null);
  if (!apps) return <p className="empty-note">Loading apps…</p>;

  const sorted = [...apps].sort((left, right) => {
    if (sort === "name") return left.name.localeCompare(right.name);
    if (sort === "lastUsed") {
      // Unknown dates go last: "we don't know" isn't the same as "least used".
      if (!left.lastUsed || !right.lastUsed) return (left.lastUsed ? 0 : 1) - (right.lastUsed ? 0 : 1);
      return left.lastUsed.localeCompare(right.lastUsed);
    }
    return right.bytes + right.dataBytes - (left.bytes + left.dataBytes);
  });
  const largest = Math.max(0, ...apps.map((app) => app.bytes + app.dataBytes));

  return (
    <div className="apps">
      <header className="list-head">
        <div>
          <h1 className="list-title">Apps</h1>
          <p className="list-description">
            {windowsPC ? "Select apps to uninstall. Sizes include matched data on this drive. Windows may ask for confirmation." : <>What each app really takes. That's the app itself plus everything it stored: settings, caches, and
            anything you made or downloaded inside it. Removing an app moves both to the Trash, unless you
            untick its data.</>}
          </p>
        </div>
      </header>
      {windowsPC && <>
        <button className="button button-quiet" onClick={() => api.runFix("apps").catch(e => setSettingsError(String(e)))}>Open installed apps in Settings</button>
        {settingsError && <p role="alert" className="inline-error">{settingsError}</p>}
      </>}
      <div className="list-toolbar">
        <div className="segmented" role="group" aria-label="Sort">
          {(
            [
              ["size", "Largest"],
              ["lastUsed", "Least used"],
              ["name", "Name"],
            ] as [Sort, string][]
          ).map(([id, label]) => (
            <button key={id} className={sort === id ? "active" : ""} aria-pressed={sort === id} onClick={() => setSort(id)}>
              {label}
            </button>
          ))}
        </div>
      </div>
      {windowsPC && apps.length === 0 && <p className="empty-note">No registered apps were found. Check Installed apps in Settings.</p>}
      <ul className="item-list">
        {sorted.map((app) => {
          const total = app.bytes + app.dataBytes;
          const checked = selection.has(app.path);
          return (
            <li key={app.path} className={`item-row${checked ? " checked" : ""}`}>
              <div className="item-line app-line">
                <span className="item-check">
                  {!app.needsAdmin && (
                    <input type="checkbox" checked={checked} onChange={() => onToggleApp(app)} aria-label={`Select ${app.name}`} />
                  )}
                </span>
                <AppIcon path={app.path} />
                <span className="item-text">
                  <span className="item-name">{app.name}</span>
                  <span className="item-meta" title={!windowsPC && app.needsAdmin ? "Removing it needs your password, so drag it to the Trash in Finder." : undefined}>
                    {lastOpened(app.lastUsed)}
                    {windowsPC && app.packaged && " · Store"}
                    {windowsPC && app.needsAdmin && " · Managed by Windows"}
                    {!windowsPC && app.needsAdmin && " · remove in Finder"}
                  </span>
                </span>
                <span className="app-split">
                  App {windowsPC && !app.bytes ? "—" : formatBytes(app.bytes)}
                  {app.dataBytes > 0 && ` · data ${formatBytes(app.dataBytes)}`}
                </span>
                <span className="size-cell">
                  {windowsPC && !total ? "—" : formatBytes(total)}
                  <span className="magnitude" style={{ width: barWidth(total, largest) }} />
                </span>
              </div>
              {checked && app.data.length > 0 && (
                <label className="app-data-choice">
                  <input
                    type="checkbox"
                    checked={app.data.every((data) => selection.has(data.path))}
                    onChange={() => onToggleData(app)}
                  />
                  {windowsPC ? "Move remaining app data to the Recycle Bin" : "Also remove its data"} ({formatBytes(app.dataBytes)}).
                  {!windowsPC && " Untick to keep your settings and files for a reinstall."}
                </label>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
