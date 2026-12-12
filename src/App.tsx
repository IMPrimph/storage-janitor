import { windowsPC, setSystemDrive } from "./platform";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { homeDir } from "@tauri-apps/api/path";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { AppWindow, History, Lock, MemoryStick, PieChart, RotateCw, Settings, ShieldCheck, Sparkles, X } from "lucide-react";
import { api, type Drive, type AppRow, type BoxDetail, type Fix, type Growth, type Home, type Overview, type RemovalReport } from "./api";
import { FixSheet } from "./components/Fixes";
import { ReviewSheet, SelectionBar } from "./components/Selection";
import { formatBytes, formatRelative } from "./format";
import { diskSegments, systemDataSize } from "./segments";
import { appSelection, AppsScreen } from "./screens/AppsScreen";
import { HistoryScreen } from "./screens/HistoryScreen";
import { HomeScreen } from "./screens/HomeScreen";
import { ListScreen } from "./screens/ListScreen";
import { MemoryScreen } from "./screens/MemoryScreen";
import { Onboarding } from "./screens/Onboarding";
import { Scanning } from "./screens/Scanning";
import { SettingsScreen } from "./screens/SettingsScreen";
import { SpaceScreen, type SpaceTab } from "./screens/SpaceScreen";
import "./App.css";

type Phase = "onboarding" | "access" | "scanning" | "ready" | "failed";
type Section = "home" | "space" | "apps" | "memory" | "history" | "settings";
/** What a list screen shows. Suggestion items are read from the latest data on every render, and a
 *  category is read again whenever `dataVersion` changes, so a removal never leaves stale rows behind. */
type ListRoute = { kind: "safe" } | { kind: "recommendation"; id: string } | { kind: "category"; id: string };

const WELCOMED_KEY = "storage-janitor.welcomed";
const ALWAYS_TRASH_KEY = "storage-janitor.always-trash";

function readFlag(key: string): boolean {
  try {
    return localStorage.getItem(key) === "yes";
  } catch {
    return false;
  }
}

function writeFlag(key: string, value: boolean) {
  try {
    localStorage.setItem(key, value ? "yes" : "no");
  } catch {
    // storage unavailable: the choice lasts until the app closes
  }
}

const readWelcomed = () => readFlag(WELCOMED_KEY);
const rememberWelcomed = () => writeFlag(WELCOMED_KEY, true);

/** Dev-only: `?screen=space` etc. opens a screen directly (for the headless screenshot harness). */
const devScreen = import.meta.env.DEV ? new URLSearchParams(window.location.search).get("screen") : null;
const DEV_SPACE_TABS: Record<string, SpaceTab> = { grew: "grew", categories: "categories", folders: "folders" };

function App() {
  const [phase, setPhase] = useState<Phase>(
    devScreen === "welcome" ? "onboarding" : devScreen === "access" ? "access" : readWelcomed() || devScreen ? "scanning" : "onboarding",
  );
  const [home, setHome] = useState<Home | null>(null);
  const [overview, setOverview] = useState<Overview | null>(null);
  const [apps, setApps] = useState<AppRow[] | null>(null);
  const [fixes, setFixes] = useState<Fix[]>([]);
  const [openFix, setOpenFix] = useState<Fix | null>(null);
  const [growth, setGrowth] = useState<Growth | null>(null);
  const [exclusions, setExclusions] = useState<string[]>([]);
  const [drives, setDrives] = useState<Drive[]>([]);
  const [driveId, setDriveId] = useState<string>();
  const [expectedBytes, setExpectedBytes] = useState(0);
  const [scannedAt, setScannedAt] = useState<Date | null>(null);
  const [section, setSection] = useState<Section>(
    devScreen && devScreen in DEV_SPACE_TABS
      ? "space"
      : devScreen === "space" || devScreen === "apps" || devScreen === "memory" || devScreen === "history" || devScreen === "settings"
        ? devScreen
        : "home",
  );
  const [spaceTab, setSpaceTab] = useState<SpaceTab>((devScreen && DEV_SPACE_TABS[devScreen]) || "biggest");
  // "See what's in it" on Home opens By category at the System Data heading.
  const [atSystemData, setAtSystemData] = useState(false);
  const [folder, setFolder] = useState<string | null>(null);
  const [alwaysTrash, setAlwaysTrash] = useState(() => readFlag(ALWAYS_TRASH_KEY));
  /** What went wrong keeping the screen up to date, as a short sentence; shown above the content. */
  const [refreshError, setRefreshError] = useState<string | null>(null);
  const [list, setList] = useState<ListRoute | null>(null);
  const [selection, setSelection] = useState<Map<string, BoxDetail>>(new Map());
  const [reviewPaths, setReviewPaths] = useState<string[] | null>(null);
  /** Goes up whenever something was removed, so lists that load their own data read it again. */
  const [dataVersion, setDataVersion] = useState(0);
  const [homePath, setHomePath] = useState("");
  const [scanError, setScanError] = useState<string | null>(null);
  const [rescanAfterReview, setRescanAfterReview] = useState(false);
  const [update, setUpdate] = useState<Update | null>(null);
  const [updating, setUpdating] = useState(false);
  const [updateError, setUpdateError] = useState<string | null>(null);
  const firstScanStarted = useRef(false);
  const [, setClock] = useState(0);

  const refresh = useCallback(async () => {
    const [nextHome, nextOverview, nextApps, nextFixes, nextGrowth, nextExclusions] = await Promise.all([
      api.home(),
      api.overview(),
      api.apps(),
      api.fixes(),
      api.growth(),
      api.exclusions(),
    ]);
    if (windowsPC) setSystemDrive(nextOverview?.disk?.volumes[0]?.label);
    setHome(nextHome);
    setOverview(nextOverview);
    setApps(nextApps);
    setFixes(nextFixes ?? []);
    setGrowth(nextGrowth);
    setExclusions(nextExclusions ?? []);
  }, []);

  const scan = useCallback(async (requested = driveId) => {
    rememberWelcomed();
    setPhase("scanning");
    setSelection(new Map());
    setList(null);
    setFolder(null);
    setScanError(null);
    setRefreshError(null);
    // A sheet left open would come back after the scan showing items that are no longer there.
    setReviewPaths(null);
    setOpenFix(null);
    try {
      let id = requested;
      if (windowsPC) {
        const available = await api.drives();
        setDrives(available);
        id ??= available.find((drive) => drive.system)?.id;
        if (!id) throw new Error("No readable system drive. Connect a drive and try again.");
        setDriveId(id);
        const target = available.find((drive) => drive.id === id);
        setExpectedBytes(target ? target.capacity - target.free : 0);
      }
      await api.startScan(id);
      await refresh();
      setScannedAt(new Date());
      setPhase("ready");
    } catch (scanFailure) {
      setScanError(String(scanFailure));
      setPhase("failed");
    }
  }, [refresh, driveId]);

  useEffect(() => {
    homeDir()
      .then((path) => setHomePath((windowsPC ? path.replace(/\\/g, "/").replace(/^[A-Za-z]:/, "") : path).replace(/\/$/, "")))
      .catch(() => undefined);
    check()
      .then((available) => available && setUpdate(available))
      .catch(() => undefined);
    // In development StrictMode runs this effect twice; a second scan would cancel the first.
    if (phase === "scanning" && !firstScanStarted.current) {
      firstScanStarted.current = true;
      scan();
    }
    const timer = setInterval(() => setClock((tick) => tick + 1), 30_000);
    return () => clearInterval(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  useEffect(() => {
    if (windowsPC) {
      // Refresh mounted drives when the user connects a disk and returns to the app.
      const reload = () => api.drives().then(setDrives).catch(() => undefined);
      window.addEventListener("focus", reload);
      const interval = setInterval(reload, 15000);
      return () => {
        window.removeEventListener("focus", reload);
        clearInterval(interval);
      };
    }
    if (phase !== "scanning") return;
    api.disk().then((disk) => {
      const dataVolume = disk?.volumes.find((volume) => volume.mountPoint === "/System/Volumes/Data");
      if (dataVolume) setExpectedBytes(dataVolume.usedBytes);
    });
  }, [phase]);

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      const sheetOpen = reviewPaths !== null || openFix !== null;
      if ((windowsPC ? event.ctrlKey : event.metaKey) && event.key.toLowerCase() === "r" && phase === "ready" && !sheetOpen) {
        event.preventDefault();
        scan();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [phase, scan, reviewPaths, openFix]);

  // Dev harness: open one list screen, or the removal sheet, directly.
  useEffect(() => {
    if (home && devScreen === "categories") setAtSystemData(true);
    if (home && devScreen === "review") setReviewPaths(home.safe.map((item) => item.path));
    if (home && devScreen === "fix" && fixes.length > 0) setOpenFix(fixes[0]);
    if (!home || !devScreen?.startsWith("list:")) return;
    const id = devScreen.slice(5);
    if (id === "safe") {
      select(home.safe, true);
      setList({ kind: "safe" });
    } else if (home.recommendations.some((candidate) => candidate.id === id)) {
      setList({ kind: "recommendation", id });
    } else {
      setList({ kind: "category", id });
    }
  }, [home]);

  const segments = useMemo(() => (overview ? diskSegments(overview) : []), [overview]);

  /** Re-reads every view; says so above the content if that fails. */
  const refreshOrReport = () =>
    refresh().then(
      () => setRefreshError(null),
      () => setRefreshError("Couldn't update the numbers."),
    );

  const toggle = (item: BoxDetail) =>
    setSelection((current) => {
      const next = new Map(current);
      if (next.has(item.path)) next.delete(item.path);
      else next.set(item.path, item);
      return next;
    });

  const select = (items: BoxDetail[], selected: boolean) =>
    setSelection((current) => {
      const next = new Map(current);
      items.forEach((item) => (selected ? next.set(item.path, item) : next.delete(item.path)));
      return next;
    });

  const toggleApp = (app: AppRow) => {
    const selecting = !selection.has(app.path);
    const items = appSelection(app);
    select(windowsPC && selecting ? items.slice(0, 1) : items, selecting);
  };
  const toggleAppData = (app: AppRow) => {
    const data = appSelection(app).slice(1);
    select(data, !data.every((item) => selection.has(item.path)));
  };

  async function onRemoved(report: RemovalReport) {
    if (report.results.some(({ outcome }) => outcome.status === "uninstalled")) {
      setRescanAfterReview(true);
    }
    setSelection((current) => {
      const next = new Map(current);
      report.results.forEach((result) => next.delete(result.path));
      // Something ticked inside a removed folder went with it, so it has no result of its own.
      const removed = report.results.filter(({ outcome }) => outcome.status === "deleted" || outcome.status === "trashed");
      [...next.keys()]
        .filter((path) => removed.some((result) => path.startsWith(`${result.path}/`)))
        .forEach((path) => next.delete(path));
      return next;
    });
    setDataVersion((version) => version + 1);
    await refreshOrReport();
  }

  // Never suggest a folder again (or allow it again); the suggestions are re-read without it.
  const setExcluded = (path: string, excluded: boolean) =>
    api
      .setExcluded(path, excluded)
      .then(() => {
        setSelection((current) => {
          const next = new Map(current);
          if (excluded) next.delete(path);
          return next;
        });
        return refreshOrReport();
      })
      .catch(() => setRefreshError("Couldn't save that choice."));

  async function installUpdate() {
    if (!update || updating) return;
    setUpdating(true);
    setUpdateError(null);
    try {
      await update.downloadAndInstall();
      await relaunch();
    } catch (installError) {
      setUpdateError(String(installError));
      setUpdating(false);
    }
  }

  if (phase === "onboarding" || phase === "access") {
    return (
      <Onboarding
        onScan={() => scan()}
        startAtAccess={phase === "access"}
        onCancel={home && overview ? () => setPhase("ready") : undefined}
      />
    );
  }
  if (phase === "failed") {
    return (
      <main className="scanning" data-tauri-drag-region>
        <div className="scanning-card">
          <h1 className="scanning-title">The scan didn't finish.</h1>
          <p className="scan-hint">{scanError}</p>
          <button className="button button-primary" onClick={() => scan()}>
            Try again
          </button>
          {windowsPC && drives.map((drive) => (
            <button className="button button-quiet" key={drive.id} onClick={() => scan(drive.id)}>Scan {drive.root}</button>
          ))}
        </div>
      </main>
    );
  }
  if (phase === "scanning" || !home || !overview) {
    return <Scanning expectedBytes={expectedBytes} onCancel={() => api.cancelScan()} />;
  }

  const go = (next: Section) => {
    setList(null);
    setAtSystemData(false);
    setSection(next);
  };
  const navItem = (id: Section, label: string, icon: React.ReactNode, trailing?: string) => {
    const active = section === id && !list;
    return (
      <button className={`nav-item${active ? " active" : ""}`} aria-current={active ? "page" : undefined} onClick={() => go(id)} title={label}>
        {icon}
        <span className="nav-label">{label}</span>
        {trailing && <span className="nav-size">{trailing}</span>}
      </button>
    );
  };
  const openCategory = (id: string) => setList({ kind: "category", id });
  // The list's title, description and items, from the latest data.
  const listView = (() => {
    if (!list) return null;
    if (list.kind === "safe") {
      return {
        title: "Safe to delete",
        description: "Caches, logs and build files that apps rebuild on their own. Untick anything you'd rather keep.",
        items: home.safe,
      };
    }
    if (list.kind === "recommendation") {
      const recommendation = home.recommendations.find((candidate) => candidate.id === list.id);
      return recommendation
        ? { title: recommendation.title, description: recommendation.detail, items: recommendation.items }
        : { title: "All done", description: "Nothing left here.", items: [] };
    }
    const category = overview.categories.find((candidate) => candidate.id === list.id);
    return { title: category?.name ?? "Category", description: category?.description ?? "", categoryId: list.id };
  })();
  // The toolbar names where you are; Apps, Memory, History and Settings carry their own heading instead.
  const toolbarTitle = { home: "Free up space", space: "What's using space", apps: "", memory: "", history: "", settings: "" }[section];

  return (
    <div className="app">
      <aside className="sidebar">
        <div className="sidebar-drag" data-tauri-drag-region />
        <nav className="sidebar-nav" aria-label="Main">
          {navItem("home", "Free up space", <Sparkles size={17} />, home.safeBytes > 0 ? formatBytes(home.safeBytes) : undefined)}
          {navItem("space", "What's using space", <PieChart size={17} />)}
          {navItem("apps", "Apps", <AppWindow size={17} />, apps ? String(apps.length) : undefined)}
          {navItem("memory", "Memory", <MemoryStick size={17} />)}
          {navItem("history", "History", <History size={17} />)}
        </nav>
        <div className="sidebar-foot">
          {navItem("settings", "Settings", <Settings size={17} />)}
          {!windowsPC && (home.fullDiskAccess === false ? (
            <button className="access-pill off" onClick={() => setPhase("access")} title="Allow Full Disk Access">
              <Lock size={14} /> <span className="nav-label">Allow Full Disk Access</span>
            </button>
          ) : (
            <span className="access-pill on">
              <ShieldCheck size={14} /> <span className="nav-label">Full Disk Access on</span>
            </span>
          ))}
        </div>
      </aside>

      <div className="main">
        <header className="toolbar" data-tauri-drag-region>
          <div className="toolbar-title" data-tauri-drag-region>
            {toolbarTitle}
          </div>
          {windowsPC && (
            <select className="drive-picker" aria-label="Drive to scan" title="Choose a drive to scan"
              value={driveId} onChange={(event) => scan(event.currentTarget.value)}>
              {!drives.some((drive) => drive.id === driveId) && <option value={driveId} disabled>Disconnected</option>}
              {drives.map((drive) => (
                <option key={drive.id} value={drive.id}>
                  {drive.root.slice(0, 2)} · {formatBytes(drive.free)} free
                </option>
              ))}
            </select>
          )}
          <span className="toolbar-meta" data-tauri-drag-region>
            {scannedAt && `Scanned ${formatRelative(scannedAt)}`}
          </span>
          <button className="button button-quiet" onClick={() => scan()} title={windowsPC ? "Scan again (Ctrl+R)" : "Scan again (⌘R)"}>
            <RotateCw size={15} /> Scan again
          </button>
        </header>

        {update && (
          <div className="update-banner" role="status">
            <span>
              {updateError ? (
                <>
                  <b>The update couldn't be installed.</b> {updateError}
                </>
              ) : (
                <>
                  A new version is available — <b>v{update.version}</b>
                </>
              )}
            </span>
            <button className="button button-primary" onClick={installUpdate} disabled={updating}>
              {updating ? "Installing…" : updateError ? "Try again" : "Install & restart"}
            </button>
            <button className="icon-button" onClick={() => setUpdate(null)} disabled={updating} aria-label="Dismiss update">
              <X size={15} />
            </button>
          </div>
        )}

        <main className="content">
          {refreshError && (
            <div className="notice" role="alert">
              <p>
                <b>{refreshError}</b> What you see may be out of date.
              </p>
              <button className="button button-quiet" onClick={() => scan()}>
                Scan again
              </button>
            </div>
          )}
          {home.partial && (
            <div className="notice partial-notice" role="status">
              <p>
                <b>The scan was stopped early,</b> so these numbers are incomplete.
              </p>
              <button className="button button-quiet" onClick={() => scan()}>
                Scan again
              </button>
            </div>
          )}
          {listView ? (
            <ListScreen
              key={list ? `${list.kind}-${"id" in list ? list.id : ""}` : ""}
              title={listView.title}
              description={listView.description}
              categoryId={"categoryId" in listView ? listView.categoryId : undefined}
              items={"items" in listView ? listView.items : undefined}
              selection={selection}
              onToggle={toggle}
              onSelect={select}
              onBack={() => {
                // "See what's included" ticked everything safe; leaving the list unticks it again.
                if (list?.kind === "safe") select(home.safe, false);
                setList(null);
              }}
              home={homePath}
              dataVersion={dataVersion}
              onExclude={list?.kind === "category" ? undefined : (item) => setExcluded(item.path, true)}
            />
          ) : section === "home" ? (
            <HomeScreen
              home={home}
              onFreeSafe={() => setReviewPaths(home.safe.map((item) => item.path))}
              onReviewSafe={() => {
                select(home.safe, true);
                setList({ kind: "safe" });
              }}
              onOpenRecommendation={(recommendation) => setList({ kind: "recommendation", id: recommendation.id })}
              onAllowAccess={() => setPhase("access")}
              fixes={fixes}
              onOpenFix={setOpenFix}
              onFreePaths={setReviewPaths}
              homePath={homePath}
              systemDataSize={systemDataSize(segments)}
              onOpenSystemData={() => {
                setSpaceTab("categories");
                setAtSystemData(true);
                setSection("space");
              }}
            />
          ) : section === "space" ? (
            <SpaceScreen
              overview={overview}
              segments={segments}
              home={homePath}
              selection={selection}
              onToggle={toggle}
              onOpenCategory={openCategory}
              onAllowAccess={() => setPhase("access")}
              growth={growth}
              tab={spaceTab}
              onTab={(tab) => {
                setSpaceTab(tab);
                setAtSystemData(false);
              }}
              atSystemData={atSystemData}
              folder={folder}
              onFolder={setFolder}
              dataVersion={dataVersion}
            />
          ) : section === "apps" ? (
            <AppsScreen apps={apps} selection={selection} onToggleApp={toggleApp} onToggleData={toggleAppData} />
          ) : section === "memory" ? (
            <MemoryScreen />
          ) : section === "settings" ? (
            <SettingsScreen
              alwaysTrash={alwaysTrash}
              onAlwaysTrash={(value) => {
                setAlwaysTrash(value);
                writeFlag(ALWAYS_TRASH_KEY, value);
              }}
              fullDiskAccess={home.fullDiskAccess}
              onAllowAccess={() => setPhase("access")}
              home={homePath}
              exclusions={exclusions}
              onAllowAgain={(path) => setExcluded(path, false)}
            />
          ) : (
            <HistoryScreen home={homePath} refreshKey={dataVersion} />
          )}
        </main>

        <SelectionBar selection={selection} onClear={() => setSelection(new Map())} onReview={() => setReviewPaths([...selection.keys()])} />
      </div>

      {reviewPaths && (
        <ReviewSheet
          paths={reviewPaths}
          details={new Map([...home.safe.map((item) => [item.path, item] as const), ...selection])}
          home={homePath}
          defaultAlwaysTrash={alwaysTrash}
          onClose={() => {
            setReviewPaths(null);
            if (rescanAfterReview) {
              setRescanAfterReview(false);
              scan();
            }
          }}
          onRemoved={onRemoved}
        />
      )}
      {openFix && (
        <FixSheet
          fix={openFix}
          onClose={() => setOpenFix(null)}
          onDone={() => {
            setDataVersion((version) => version + 1);
            refreshOrReport();
          }}
        />
      )}
    </div>
  );
}

export default App;
