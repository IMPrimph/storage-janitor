import { useEffect, useRef } from "react";
import { ChevronRight, Lock } from "lucide-react";
import type { BoxDetail, Growth, Overview } from "../api";
import { ItemList } from "../components/ItemList";
import { StorageBar } from "../components/StorageBar";
import { formatBytes, formatCount, formatDateTime } from "../format";
import { GET_FULL_VERSION } from "../pricing";
import { roomStyle } from "../rooms";
import { systemDataSize, type Segment } from "../segments";
import { FilesScreen } from "./FilesScreen";

export type SpaceTab = "biggest" | "grew" | "categories" | "folders";

const TABS: [SpaceTab, string][] = [
  ["biggest", "Biggest items"],
  ["grew", "What grew"],
  ["categories", "By category"],
  ["folders", "Folders"],
];

/**
 * Where the space went: the whole disk in one bar, then the biggest items on the
 * Mac (each explained), or by category, or folder by folder.
 */
export function SpaceScreen({
  overview,
  segments,
  home,
  selection,
  onToggle,
  onOpenCategory,
  onAllowAccess,
  growth,
  licensed,
  tab,
  onTab,
  atSystemData,
  folder,
  onFolder,
  dataVersion,
  onUnlock,
}: {
  /** The open tab lives in the app, so coming back from a list returns to it. */
  tab: SpaceTab;
  onTab: (tab: SpaceTab) => void;
  /** Opened from "See what's in it": By category starts at the System Data heading. */
  atSystemData: boolean;
  /** The folder open in the Folders tab; null is the top of the disk. */
  folder: string | null;
  onFolder: (path: string | null) => void;
  /** Changes whenever something was removed, so listings are read again. */
  dataVersion: number;
  growth: Growth | null;
  licensed: boolean;
  onUnlock: () => void;
  overview: Overview;
  segments: Segment[];
  home: string;
  selection: Map<string, BoxDetail>;
  onToggle: (item: BoxDetail) => void;
  onOpenCategory: (id: string) => void;
  onAllowAccess: () => void;
}) {
  const tabButtons = useRef<Map<SpaceTab, HTMLButtonElement>>(new Map());
  const disk = overview.disk;
  const total = disk?.containerBytes ?? segments.reduce((sum, segment) => sum + segment.bytes, 0);
  const used = total - (disk?.freeBytes ?? 0);

  const openSegment = (segment: Segment) => {
    if (segment.kind === "category") onOpenCategory(segment.id);
    if (segment.kind === "not_visible" && overview.fullDiskAccess === false) onAllowAccess();
  };

  return (
    <div className="space">
      <header className="space-head">
        <h1 className="space-figure">
          {formatBytes(used)} <span>used of {formatBytes(total)}</span>
        </h1>
      </header>
      <StorageBar segments={segments} totalBytes={total} onOpen={openSegment} />
      {overview.fullDiskAccess === false && overview.notVisibleBytes > 0 && (
        <div className="notice">
          <Lock size={18} aria-hidden="true" />
          <p>
            <b>Up to {formatBytes(overview.notVisibleBytes)} not checked yet.</b> Some of it is in folders macOS
            keeps private (like Photos, Mail and Messages) until you allow Full Disk Access; the rest belongs to macOS
            itself.
          </p>
          <button className="button button-quiet" onClick={onAllowAccess}>
            Allow access
          </button>
        </div>
      )}

      <div
        className="tabs"
        role="tablist"
        aria-label="View"
        onKeyDown={(event) => {
          // Arrow keys move between tabs; only the open tab is in the Tab order.
          const step = event.key === "ArrowRight" ? 1 : event.key === "ArrowLeft" ? -1 : 0;
          if (step === 0) return;
          event.preventDefault();
          const current = TABS.findIndex(([id]) => id === tab);
          const [next] = TABS[(current + step + TABS.length) % TABS.length];
          onTab(next);
          tabButtons.current.get(next)?.focus();
        }}
      >
        {TABS.map(([id, label]) => (
          <button
            key={id}
            id={`space-tab-${id}`}
            ref={(button) => {
              if (button) tabButtons.current.set(id, button);
            }}
            role="tab"
            aria-selected={tab === id}
            aria-controls="space-panel"
            tabIndex={tab === id ? 0 : -1}
            className={`tab${tab === id ? " active" : ""}`}
            onClick={() => onTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      <div id="space-panel" role="tabpanel" aria-labelledby={`space-tab-${tab}`}>
        {tab === "biggest" && (
          <section aria-label="Biggest items">
            <p className="section-note">The largest things on your Mac, whatever folder they're in. Open one to see what it is.</p>
            <ItemList items={overview.biggest} selection={selection} onToggle={onToggle} home={home} showCategory />
          </section>
        )}
        {tab === "grew" && (
          <GrowthList growth={growth} licensed={licensed} home={home} selection={selection} onToggle={onToggle} onUnlock={onUnlock} />
        )}
        {tab === "categories" && <CategoryRows segments={segments} onOpen={openSegment} atSystemData={atSystemData} />}
        {tab === "folders" && <FilesScreen home={home} path={folder} onPath={onFolder} dataVersion={dataVersion} />}
      </div>
    </div>
  );
}

function CategoryRows({
  segments,
  onOpen,
  atSystemData,
}: {
  segments: Segment[];
  onOpen: (segment: Segment) => void;
  atSystemData: boolean;
}) {
  const everyday = segments.filter((segment) => !segment.systemData && segment.kind !== "free");
  const systemData = segments.filter((segment) => segment.systemData);
  const systemHeading = useRef<HTMLHeadingElement>(null);

  useEffect(() => {
    if (!atSystemData) return;
    systemHeading.current?.scrollIntoView({ block: "start" });
    systemHeading.current?.focus({ preventScroll: true });
  }, [atSystemData]);

  const rows = (list: Segment[]) => (
    <ul className="category-rows">
      {list.map((segment) => {
        const style = roomStyle(segment.id);
        const Icon = style.icon;
        const openable = segment.kind === "category";
        const content = (
          <>
            <span className="category-chip" style={{ background: style.color, color: style.ink }} aria-hidden="true">
              <Icon size={15} strokeWidth={2.25} />
            </span>
            <span className="item-text">
              <span className="item-name">{segment.name}</span>
              <span className="item-meta">{segment.description}</span>
            </span>
            <span className="size-cell">{formatBytes(segment.bytes)}</span>
            {openable ? <ChevronRight size={16} className="row-chevron" aria-hidden="true" /> : <span className="row-chevron" />}
          </>
        );
        return (
          <li key={segment.id}>
            {openable ? (
              <button className="category-row" onClick={() => onOpen(segment)}>
                {content}
              </button>
            ) : (
              <div className="category-row static">{content}</div>
            )}
          </li>
        );
      })}
    </ul>
  );
  return (
    <section aria-label="By category">
      {rows(everyday)}
      {systemData.length > 0 && (
        <>
          <h2 className="section-title with-total" tabIndex={-1} ref={systemHeading}>
            System Data <span>{systemDataSize(segments)}</span>
          </h2>
          <p className="section-note">macOS lumps these together as “System Data”. Here's what's actually in it.</p>
          {rows(systemData)}
        </>
      )}
    </section>
  );
}

/** What is bigger than at an earlier scan, most-grown first. */
function GrowthList({
  growth,
  licensed,
  home,
  selection,
  onToggle,
  onUnlock,
}: {
  growth: Growth | null;
  licensed: boolean;
  home: string;
  selection: Map<string, BoxDetail>;
  onToggle: (item: BoxDetail) => void;
  onUnlock: () => void;
}) {
  if (!growth || growth.since === null) {
    return (
      <p className="empty-note">
        Nothing to compare yet. StorageJanitor remembers the sizes from each scan, so the next scan can show what grew
        {licensed ? "." : " (full version)."}
      </p>
    );
  }
  const since = formatDateTime(growth.since);
  if (growth.itemCount === 0) {
    return <p className="empty-note">Nothing has grown noticeably since the scan on {since}.</p>;
  }
  if (growth.locked) {
    return (
      <div className="notice neutral">
        <p>
          <b>
            {formatCount(growth.itemCount, "thing")} grew by {formatBytes(growth.grewBytes)}
          </b>{" "}
          since the scan on {since}. Seeing which ones is part of the full version.
        </p>
        <button className="button button-quiet" onClick={onUnlock}>
          {GET_FULL_VERSION}
        </button>
      </div>
    );
  }
  return (
    <section aria-label="What grew">
      <p className="section-note">
        {formatBytes(growth.grewBytes)} bigger than at the scan on {since}, largest growth first. Open one to see what
        it is.
      </p>
      <ItemList items={growth.items} selection={selection} onToggle={onToggle} home={home} />
    </section>
  );
}
