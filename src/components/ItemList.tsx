import { fileManager, windowsPC } from "../platform";
import { useState } from "react";
import { AlertTriangle, ChevronDown, Copy, FolderOpen } from "lucide-react";
import { api, type BoxDetail } from "../api";
import { barWidth, displayPath, formatBytes, formatCount, itemTitle } from "../format";
import { roomStyle } from "../rooms";
import { VerdictChip } from "./Verdict";

/** Items the user can check to remove: anything not marked Keep, with a real path. */
export function isSelectable(item: BoxDetail): boolean {
  return item.path !== "" && item.explanation.verdict !== "keep";
}

/**
 * A list of items, each with what it is, a verdict, and a checkbox when it can be
 * removed. Opening a row shows why, where it is, and Show in Finder. An item that
 * carries `grewBytes` shows how much it grew in place of its size.
 */
export function ItemList({
  items,
  selection,
  onToggle,
  home,
  showCategory = false,
  hideVerdict = false,
  onExclude,
}: {
  /** When given, each item offers "Don't suggest this again". */
  onExclude?: (item: BoxDetail) => void;
  items: (BoxDetail & { grewBytes?: number })[];
  selection: Map<string, BoxDetail>;
  onToggle: (item: BoxDetail) => void;
  home: string;
  showCategory?: boolean;
  /** Every item has the same verdict and the screen already says which. */
  hideVerdict?: boolean;
}) {
  const [openPath, setOpenPath] = useState<string | null>(null);
  const [revealError, setRevealError] = useState<string | null>(null);
  const [copiedPath, setCopiedPath] = useState<string | null>(null);

  async function reveal(path: string) {
    setRevealError(null);
    try {
      await api.revealInFinder(path);
    } catch (revealFailure) {
      setRevealError(String(revealFailure));
    }
  }

  async function copyPath(path: string) {
    setRevealError(null);
    try {
      await navigator.clipboard.writeText(windowsPC ? displayPath(path, home) : path);
      setCopiedPath(path);
      // "Copied" is a confirmation, not a state: the button goes back to its label.
      setTimeout(() => setCopiedPath((current) => (current === path ? null : current)), 2000);
    } catch {
      setRevealError("Couldn't copy the path.");
    }
  }

  const shownBytes = (item: BoxDetail & { grewBytes?: number }) => item.grewBytes ?? item.bytes;
  const largest = Math.max(0, ...items.map(shownBytes));

  return (
    <>
      {revealError && <p className="inline-error">{revealError}</p>}
      <ul className={`item-list${items.some(isSelectable) ? "" : " read-only"}${hideVerdict ? " one-verdict" : ""}`}>
        {items.map((item, index) => {
          // Rows without a path ("9 small files") can share a name.
          const key = item.path || `${item.name}-${index}`;
          const expanded = openPath === key;
          const selectable = isSelectable(item);
          const checked = selection.has(item.path);
          const title = itemTitle(item, home);
          const room = roomStyle(item.explanation.category);
          return (
            <li key={key} className={`item-row${expanded ? " expanded" : ""}${checked ? " checked" : ""}`}>
              <div className="item-line">
                <span className="item-check">
                  {selectable ? (
                    <input
                      type="checkbox"
                      checked={checked}
                      onChange={() => onToggle(item)}
                      aria-label={`Select ${title.primary}`}
                    />
                  ) : null}
                </span>
                <button className="item-main" aria-expanded={expanded} onClick={() => setOpenPath(expanded ? null : key)}>
                  <span className="item-text">
                    <span className="item-name">{title.primary}</span>
                    <span className="item-meta">
                      {showCategory && <span className="room-dot" style={{ background: room.color }} aria-hidden="true" />}
                      {title.secondary}
                      {item.grewBytes !== undefined && ` · now ${formatBytes(item.bytes)}`}
                    </span>
                  </span>
                  {!hideVerdict && <VerdictChip verdict={item.explanation.verdict} />}
                  <span className="size-cell">
                    {item.grewBytes !== undefined && "+"}
                    {formatBytes(shownBytes(item))}
                    <span className="magnitude" style={{ width: barWidth(shownBytes(item), largest) }} />
                  </span>
                  <ChevronDown size={16} className="row-chevron" aria-hidden="true" />
                </button>
              </div>
              {expanded && (
                <div className="item-detail">
                  <p className="item-description">{item.explanation.description}</p>
                  {item.explanation.why && <p className="item-why">{item.explanation.why}</p>}
                  <dl className="item-facts">
                    {item.path && (
                      <>
                        <dt>Where</dt>
                        <dd className="path-text" title={item.path}>
                          {displayPath(item.path, home)}
                        </dd>
                      </>
                    )}
                    {!item.path.startsWith("app:") && <><dt>Contains</dt>
                    <dd>{formatCount(item.fileCount, "file")}</dd></>}
                  </dl>
                  {item.unreadableFolders > 0 && (
                    <p className="item-warning">
                      <AlertTriangle size={15} aria-hidden="true" />
                      {formatCount(item.unreadableFolders, "folder")} inside couldn't be read, so it may be bigger.
                    </p>
                  )}
                  {item.path && !item.path.startsWith("app:") && (
                    <div className="item-actions">
                      <button className="button button-quiet" onClick={() => reveal(item.path)}>
                        <FolderOpen size={15} /> Show in {fileManager}
                      </button>
                      <button className="button button-quiet" onClick={() => copyPath(item.path)}>
                        <Copy size={15} /> {copiedPath === item.path ? "Copied" : "Copy path"}
                      </button>
                      {onExclude && (
                        <button className="button button-quiet" onClick={() => onExclude(item)}>
                          Don't suggest this again
                        </button>
                      )}
                    </div>
                  )}
                </div>
              )}
            </li>
          );
        })}
      </ul>
    </>
  );
}
