// Dev-only: when the UI runs in a plain browser (not inside Tauri), answer backend
// commands from real scan fixtures in /dev-fixtures (made by the `dev_fixtures`
// example), so every screen can be screenshotted headlessly. Never ships: main.tsx
// only imports this under `import.meta.env.DEV`.

type Args = Record<string, unknown> | undefined;

const HOME = "/Users/you";

/** A fixture, with the home folder of whoever made it replaced by a stand-in. */
async function fixture<T>(name: string): Promise<T | null> {
  const response = await fetch(`/dev-fixtures/${name}.json`);
  return response.ok ? (JSON.parse((await response.text()).replace(/\/Users\/[^/"]+/g, HOME)) as T) : null;
}

interface FixtureItem {
  path: string;
  bytes: number;
  explanation: { verdict: string };
}

async function knownItems(): Promise<FixtureItem[]> {
  const home = await fixture<{ safe: FixtureItem[]; recommendations: { items: FixtureItem[] }[] }>("home");
  const overview = await fixture<{ biggest: FixtureItem[] }>("overview");
  return [...(home?.safe ?? []), ...(home?.recommendations.flatMap((recommendation) => recommendation.items) ?? []), ...(overview?.biggest ?? [])];
}

const GIGABYTE = 1e9;
const query = new URLSearchParams(window.location.search);
// `?licence=free` shows the free version (`&allowance=used` with nothing left); anything else behaves as licensed.
let licensed = query.get("licence") !== "free";
const allowanceUsed = (query.get("allowance") === "used" ? 2 : 0.4) * GIGABYTE;

function licence() {
  return {
    licensed,
    licenceId: licensed ? "dev-fixture" : null,
    issued: licensed ? "2026-10-01" : null,
    allowanceBytes: 2 * GIGABYTE,
    allowanceUsed,
    allowanceLeft: licensed ? null : 2 * GIGABYTE - allowanceUsed,
  };
}

async function handle(command: string, args: Args): Promise<unknown> {
  switch (command) {
    case "get_licence":
      return licence();
    case "activate_licence":
      if (String(args?.key).trim().length < 20) throw "That doesn't look like a license key. Paste the whole key, with nothing added.";
      licensed = true;
      return licence();
    case "remove_licence":
      licensed = false;
      return licence();
    case "start_scan":
      // `?screen=scanning` keeps the scan running so its screen can be captured.
      await new Promise((resolve) => setTimeout(resolve, query.get("screen") === "scanning" ? 600_000 : 300));
      return { sizeBytes: 0, fileCount: 0, unreadableFolders: 0, cancelled: false };
    case "scan_progress":
      return {
        files: 1_234_567,
        bytes: 120e9,
        current: "Documents",
        found: [
          ["Library", 48e9],
          ["Applications", 12.6e9],
          ["Downloads", 1.9e9],
        ],
      };
    case "get_fixes":
      // Made-up examples: this Mac has no snapshots or oversized index to show.
      return [
        {
          id: "snapshots",
          title: "macOS is keeping 6 backup snapshots on this disk",
          detail: "Copies of recently changed files that macOS keeps on this disk between backups. They are counted in System Data, and macOS doesn't say how big they are.",
          bytes: null,
          action: "Remove",
          consequence: "Your files and the backups on your Time Machine disk are not touched. You lose the ability to restore the last day's versions without that disk connected.",
          needsPassword: false,
          removes: true,
          locked: !licensed,
        },
        // `&spotlight=large` shows the index after it was measured and found oversized. Measuring is
        // only offered with Full Disk Access, as in the app.
        ...(new URLSearchParams(window.location.search).get("spotlight") === "large"
          ? [
              {
                id: "spotlight",
                title: "The Spotlight index is unusually large",
                detail: "The index that makes search fast. It is normally a few GB; when it grows this big, rebuilding it usually gives most of the space back.",
                bytes: 41 * GIGABYTE,
                action: "Rebuild",
                consequence: "macOS erases the index and builds a new one. Search results are incomplete for an hour or more while it works. Nothing else changes.",
                needsPassword: true,
                removes: true,
                locked: !licensed,
              },
            ]
          : (await fixture<{ fullDiskAccess: boolean | null }>("home"))?.fullDiskAccess === true
            ? [
                {
                  id: "spotlight-measure",
                  title: "The Spotlight index hasn't been measured",
                  detail: "12.4 GB of this disk can only be read by macOS. The Spotlight index, which makes search fast, may be part of it: it is normally a few GB, but on some Macs it grows to tens of GB. Reading its size needs your password.",
                  bytes: null,
                  action: "Measure",
                  consequence: "StorageJanitor reads how big the index is. Nothing is changed or removed.",
                  needsPassword: true,
                  removes: false,
                  locked: false,
                },
              ]
            : []),
        {
          id: "restart",
          title: "Restarting your Mac gives space back",
          detail: "Memory that macOS has written to disk because apps needed more than fits in RAM. It is cleared when the Mac restarts.",
          bytes: 4.3 * GIGABYTE,
          action: null,
          consequence: "",
          needsPassword: false,
          removes: false,
          locked: false,
        },
      ];
    case "run_fix":
      await new Promise((resolve) => setTimeout(resolve, 400));
      return { freedBytes: 23.4 * GIGABYTE, message: "Removed 6 of 6 snapshots.", logError: null };
    case "get_growth": {
      // Made-up growth over real items, so the list has something to show.
      const items = (await knownItems()).slice(0, 6).map((item, index) => ({ ...item, grewBytes: Math.round(item.bytes * (0.6 - index * 0.08)) }));
      return {
        since: "2026-09-24T09:30:00Z",
        grewBytes: items.reduce((sum, item) => sum + item.grewBytes, 0),
        itemCount: items.length,
        items: licensed ? items : [],
        locked: !licensed,
      };
    }
    case "get_low_disk_warning":
      return false;
    case "set_low_disk_warning":
      return args?.enabled === true;
    case "get_memory_watch":
      // `&watch=off` shows it off, `&watch=stopped` turned on but not running.
      return { enabled: query.get("watch") !== "off", running: query.get("watch") === null };
    case "set_memory_watch":
      return { enabled: args?.enabled === true, running: args?.enabled === true };
    case "get_memory_now": {
      // `&memory=low` or `&memory=critical` shows the other states. The sizes are made up.
      const pressure = query.get("memory") === "critical" ? 4 : query.get("memory") === "low" ? 2 : 1;
      return {
        pressure,
        freePercent: pressure === 4 ? 6 : pressure === 2 ? 22 : 71,
        swapUsed: pressure === 1 ? 2.1 * GIGABYTE : 11.4 * GIGABYTE,
        apps: [
          { name: "Google Chrome", bytes: (pressure === 1 ? 3.2 : 11.6) * GIGABYTE, canQuit: true },
          { name: "node", bytes: 2.4 * GIGABYTE, canQuit: false },
          { name: "Final Cut Pro", bytes: 2.1 * GIGABYTE, canQuit: true },
          { name: "OrbStack", bytes: 1.8 * GIGABYTE, canQuit: true },
          { name: "Slack", bytes: 0.8 * GIGABYTE, canQuit: true },
          { name: "Spotify", bytes: 0.4 * GIGABYTE, canQuit: true },
        ],
      };
    }
    case "get_memory_history":
      if (query.get("history") === "empty") return { restarts: [], alerts: [] };
      return {
        alerts: [[1793400000, "Google Chrome is growing fast: It grew 8.0 GB in the last few minutes and now uses 11.6 GB. Save your work before it slows your Mac. In Chrome, Window > Task Manager shows which tab."]],
        restarts: [
          {
            time: 1793400300,
            pressure: 4,
            freePercent: 3,
            swapUsed: 14.2 * GIGABYTE,
            swapTotal: 15 * GIGABYTE,
            apps: [
              { name: "Google Chrome", bytes: 13.1 * GIGABYTE, grew: 9.4 * GIGABYTE },
              { name: "node", bytes: 2.4 * GIGABYTE, grew: 0.1 * GIGABYTE },
              { name: "Slack", bytes: 0.8 * GIGABYTE, grew: null },
            ],
          },
          {
            time: 1792000000,
            pressure: 1,
            freePercent: 68,
            swapUsed: 1.1 * GIGABYTE,
            swapTotal: 2 * GIGABYTE,
            apps: [{ name: "Google Chrome", bytes: 2.2 * GIGABYTE, grew: 0 }],
          },
        ],
      };
    case "get_exclusions":
      return [`${HOME}/Documents/archive`];
    case "set_excluded":
      return [];
    case "get_home": {
      const home = await fixture<{
        shrinkable: unknown[];
        safe: FixtureItem[];
        safeBytes: number;
        freeNowBytes: number;
        overFreeLimitBytes: number;
      }>(licensed ? "home" : "home-free");
      if (home) {
        // The real command plans the removal; here the allowance is spent item by item, in order.
        let left = licence().allowanceLeft ?? Infinity;
        for (const item of home.safe) if (item.bytes <= left) left -= item.bytes;
        home.freeNowBytes = licensed ? home.safeBytes : (licence().allowanceLeft ?? 0) - left;
        home.overFreeLimitBytes = home.safeBytes - home.freeNowBytes;
      }
      // Made-up examples: without Full Disk Access the real scan can't see Photos or Messages.
      if (home && home.shrinkable.length === 0) {
        home.shrinkable = [
          {
            path: `${HOME}/Pictures/Photos Library.photoslibrary`,
            name: "Photos Library.photoslibrary",
            bytes: 48.2 * GIGABYTE,
            explanation: {
              path: "~/Pictures/Photos Library.photoslibrary",
              title: "Photos library",
              why: "To make it smaller, turn on iCloud Photos with Optimize Mac Storage (Photos ▸ Settings ▸ iCloud), or delete photos inside Photos and then empty Recently Deleted. Never delete the library file itself.",
            },
          },
          {
            path: `${HOME}/Library/Messages/Attachments`,
            name: "Attachments",
            bytes: 17.6 * GIGABYTE,
            explanation: {
              path: "~/Library/Messages/Attachments",
              title: "Messages attachments",
              why: "Review large attachments in System Settings ▸ General ▸ Storage ▸ Messages.",
            },
          },
        ];
      }
      return home;
    }
    case "get_overview":
      return fixture("overview");
    case "get_apps":
      return (await fixture("apps")) ?? [];
    case "get_category":
      return fixture(`category-${String(args?.id)}`);
    case "get_tree":
      return fixture("tree");
    case "get_history":
      return (await fixture("history")) ?? [];
    case "get_access":
      return (await fixture<{ fullDiskAccess: boolean | null }>("home"))?.fullDiskAccess ?? null;
    case "preview_removal": {
      const items = await knownItems();
      // Like the backend: the free allowance is spent item by item, in order.
      let allowanceLeft = licence().allowanceLeft;
      return ((args?.paths as string[]) ?? []).map((path) => {
        const item = items.find((candidate) => candidate.path === path);
        const bytes = item?.bytes ?? 0;
        const chrome = path.includes("/Google/Chrome");
        const overLimit = !chrome && allowanceLeft !== null && bytes > allowanceLeft;
        if (!chrome && !overLimit && allowanceLeft !== null) allowanceLeft -= bytes;
        return {
          path,
          bytes,
          disposal: item?.explanation.verdict === "safe" && !args?.alwaysTrash ? "delete" : "trash",
          blockedReason: overLimit ? "Over the free limit" : chrome ? "Its app is open" : null,
          runningApp: chrome ? "Google Chrome" : null,
          needsLicence: overLimit,
        };
      });
    }
    case "remove_items": {
      const items = await knownItems();
      // `?removal=fails` skips everything and `?removal=partial` every third item, to show the done screen's reasons.
      const mode = query.get("removal");
      const paths = (args?.paths as string[]) ?? [];
      const failing = (index: number) => mode === "fails" || (mode === "partial" && index % 3 === 0);
      const results = paths.map((path, index) => ({
        path,
        outcome: failing(index)
          ? { status: "failed", message: "Permission denied", bytesFreed: 0 }
          : { status: "deleted", bytesFreed: items.find((candidate) => candidate.path === path)?.bytes ?? 0 },
      }));
      return {
        results,
        freedBytes: results.reduce((sum, result) => sum + result.outcome.bytesFreed, 0),
        trashedBytes: 0,
        logError: null,
        skipped: results
          .filter((result) => result.outcome.status === "failed")
          .map((result) => ({ path: result.path, reason: "Couldn't be removed: permission denied" })),
      };
    }
    case "plugin:path|resolve_directory":
      return HOME;
    default:
      return null;
  }
}

if (!("__TAURI_INTERNALS__" in window)) {
  // Lets a removal-progress listener be dropped without an error.
  (window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: () => undefined,
  };
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    invoke: (command: string, args: Args) => handle(command, args),
    transformCallback: () => 0,
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  };
}

export {};
