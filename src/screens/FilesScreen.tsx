import { windowsPC, drivePath, fileManager } from "../platform";
import { useEffect, useState } from "react";
import { ChevronRight, File, Folder, FolderOpen, LayoutGrid, List } from "lucide-react";
import { api, type TreeChild, type TreeListing } from "../api";
import { VerdictChip } from "../components/Verdict";
import { displayPath, formatBytes, formatCount } from "../format";
import { roomStyle } from "../rooms";
import { squarify } from "../treemap";

const MAP_WIDTH = 1600;
const MAP_HEIGHT = 900;

/** Every folder on the disk, largest first, each labelled with what it is when we know. */
export function FilesScreen({
  home,
  path,
  onPath: open,
  dataVersion,
}: {
  home: string;
  /** The folder being shown (null is the top of the disk); kept by the app so it survives a tab switch. */
  path: string | null;
  onPath: (path: string | null) => void;
  /** Changes whenever something was removed, so the folder is read again. */
  dataVersion: number;
}) {
  const [listing, setListing] = useState<TreeListing | null>(null);
  const [view, setView] = useState<"list" | "map">("list");
  const [revealError, setRevealError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    api.tree(path).then((loaded) => {
      if (!active) return;
      if (loaded) setListing(loaded);
      // The open folder is gone (it was just removed): back to the top.
      else if (path !== null) open(null);
    });
    return () => {
      active = false;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [path, dataVersion]);

  if (!listing) return <p className="empty-note">Loading folders…</p>;

  const crumbs = listing.path === "/" ? [] : listing.path.split("/").filter(Boolean);
  const reveal = (target: string) => {
    setRevealError(null);
    api.revealInFinder(target).catch((revealFailure) => setRevealError(String(revealFailure)));
  };

  return (
    <div className="files">
      <div className="files-bar">
        <nav className="depth-trail" aria-label="Folder path">
          <button className="crumb" onClick={() => open(null)} disabled={crumbs.length === 0}>
            {windowsPC ? drivePath("/") : "Macintosh HD"}
          </button>
          {crumbs.map((crumb, index) => {
            const crumbPath = `/${crumbs.slice(0, index + 1).join("/")}`;
            const last = index === crumbs.length - 1;
            return (
              <span key={crumbPath} className="crumb-step">
                <ChevronRight size={14} aria-hidden="true" />
                <button className="crumb" onClick={() => open(crumbPath)} disabled={last} aria-current={last ? "page" : undefined}>
                  {crumb}
                </button>
              </span>
            );
          })}
        </nav>
        <div className="segmented" role="group" aria-label="View">
          <button className={view === "list" ? "active" : ""} aria-pressed={view === "list"} onClick={() => setView("list")}>
            <List size={15} /> List
          </button>
          <button className={view === "map" ? "active" : ""} aria-pressed={view === "map"} onClick={() => setView("map")}>
            <LayoutGrid size={15} /> Map
          </button>
        </div>
      </div>
      <p className="files-summary">
        {formatBytes(listing.size)} in {listing.path === "/" ? (windowsPC ? "your system drive" : "your Mac's Data volume") : displayPath(listing.path, home)}
      </p>
      {revealError && (
        <p className="inline-error" role="alert">
          {revealError}
        </p>
      )}

      {listing.children.length === 0 ? (
        <p className="empty-note">This folder is empty or couldn't be read.</p>
      ) : view === "list" ? (
        <ul className="file-list">
          {listing.children.map((child) => (
            <FileRow key={child.path || child.name} child={child} parentSize={listing.size} onOpen={open} onReveal={reveal} />
          ))}
        </ul>
      ) : (
        <FileMap items={listing.children} onOpen={open} />
      )}
    </div>
  );
}

function FileRow({
  child,
  parentSize,
  onOpen,
  onReveal,
}: {
  child: TreeChild;
  parentSize: number;
  onOpen: (path: string) => void;
  onReveal: (path: string) => void;
}) {
  const explanation = child.explanation;
  const room = explanation ? roomStyle(explanation.category) : null;
  const share = parentSize > 0 ? child.size / parentSize : 0;
  const Icon = child.isDir ? Folder : File;
  const body = (
    <>
      <Icon size={17} className="file-icon" aria-hidden="true" />
      <span className="item-text">
        <span className="item-name">{child.name}</span>
        <span className="item-meta">
          {explanation ? (
            <>
              <span className="room-dot" style={{ background: room?.color }} aria-hidden="true" />
              {explanation.title} · {explanation.description}
            </>
          ) : (
            formatCount(child.fileCount, "file")
          )}
          {child.unreadableFolders > 0 && ` · ${formatCount(child.unreadableFolders, "folder")} couldn't be read`}
        </span>
      </span>
      {explanation ? <VerdictChip verdict={explanation.verdict} /> : <span />}
      <span className="size-cell">
        {formatBytes(child.size)}
        <span className="magnitude share" style={{ width: `${Math.max(share * 100, 1)}%` }} />
      </span>
    </>
  );
  return (
    <li className="file-row">
      {child.isDir ? (
        <button className="file-main" onClick={() => onOpen(child.path)}>
          {body}
          <ChevronRight size={16} className="row-chevron" aria-hidden="true" />
        </button>
      ) : (
        <div className="file-main static">
          {body}
          <span className="row-chevron" />
        </div>
      )}
      {child.path && (
        <button className="icon-button" title={`Show in ${fileManager}`} aria-label={`Show ${child.name} in ${fileManager}`} onClick={() => onReveal(child.path)}>
          <FolderOpen size={15} />
        </button>
      )}
    </li>
  );
}

function FileMap({ items, onOpen }: { items: TreeChild[]; onOpen: (path: string) => void }) {
  const cells = squarify(items, { x: 0, y: 0, w: MAP_WIDTH, h: MAP_HEIGHT });
  return (
    <div className="file-map">
      {cells.map((cell) => {
        const room = cell.item.explanation ? roomStyle(cell.item.explanation.category) : null;
        const labelled = cell.w / MAP_WIDTH > 0.09 && cell.h / MAP_HEIGHT > 0.08;
        const style = {
          left: `${(cell.x / MAP_WIDTH) * 100}%`,
          top: `${(cell.y / MAP_HEIGHT) * 100}%`,
          width: `${(cell.w / MAP_WIDTH) * 100}%`,
          height: `${(cell.h / MAP_HEIGHT) * 100}%`,
          background: room?.color,
          color: room?.ink,
        };
        const title = `${cell.item.name} — ${formatBytes(cell.item.size)}`;
        const content = labelled && (
          <>
            <span className="map-name">{cell.item.name}</span>
            <span className="map-size">{formatBytes(cell.item.size)}</span>
          </>
        );
        return cell.item.isDir ? (
          <button key={cell.item.path} className="map-cell" style={style} title={title} aria-label={title} onClick={() => onOpen(cell.item.path)}>
            {content}
          </button>
        ) : (
          <div key={cell.item.path || cell.item.name} className="map-cell static" style={style} title={title}>
            {content}
          </div>
        );
      })}
    </div>
  );
}
