import { useCallback, useEffect, useRef, useState } from "react";
import { CheckCircle2, X } from "lucide-react";
import { listen } from "@tauri-apps/api/event";
import { api, type BoxDetail, type Licence, type RemovalPreviewItem, type RemovalProgress, type RemovalReport } from "../api";
import { displayPath, formatBytes, formatCount, itemTitle, roomFor } from "../format";
import { allowanceText, GET_FULL_VERSION } from "../pricing";

/** What's selected for removal, pinned to the bottom of the window. */
export function SelectionBar({
  selection,
  onClear,
  onReview,
}: {
  selection: Map<string, BoxDetail>;
  onClear: () => void;
  onReview: () => void;
}) {
  if (selection.size === 0) return null;
  const total = [...selection.values()].reduce((sum, item) => sum + item.bytes, 0);
  return (
    <div className="selection-bar" role="region" aria-label="Selected items">
      <p className="selection-text" aria-live="polite">
        <b>{formatCount(selection.size, "item")}</b> selected · <b>{formatBytes(total)}</b>
      </p>
      <button className="button button-quiet" onClick={onClear}>
        Deselect all
      </button>
      <button className="button button-primary" onClick={onReview}>
        Remove…
      </button>
    </div>
  );
}

/** The point of no return: exactly what happens to each item, then the result. */
export function ReviewSheet({
  paths,
  details,
  home,
  defaultAlwaysTrash,
  licence,
  onUnlock,
  onClose,
  onRemoved,
}: {
  paths: string[];
  /** What each path is, for plain names; paths not in here show their folder name. */
  details: Map<string, BoxDetail>;
  home: string;
  /** From Settings: start with "move everything to the Trash" ticked. */
  defaultAlwaysTrash: boolean;
  /** The items are checked again when a licence is added while the sheet is open. */
  licence: Licence;
  onUnlock: () => void;
  onClose: () => void;
  onRemoved: (report: RemovalReport) => void;
}) {
  const [alwaysTrash, setAlwaysTrash] = useState(defaultAlwaysTrash);
  const [removalProgress, setRemovalProgress] = useState<RemovalProgress | null>(null);
  const [preview, setPreview] = useState<RemovalPreviewItem[] | null>(null);
  const [removing, setRemoving] = useState(false);
  const [quitting, setQuitting] = useState<string | null>(null);
  const [report, setReport] = useState<RemovalReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const dialog = useRef<HTMLDialogElement>(null);

  const refresh = useCallback(async () => {
    setPreview(await api.previewRemoval(paths, alwaysTrash));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [paths, alwaysTrash, licence.licensed]);

  // A native modal dialog traps focus and closes on Escape; focus goes back to whatever opened it.
  useEffect(() => {
    const opener = document.activeElement as HTMLElement | null;
    if (!dialog.current?.open) dialog.current?.showModal();
    return () => opener?.focus?.();
  }, []);

  useEffect(() => {
    if (!removing) return;
    // The removal can finish before the listener is registered; it is then dropped at once.
    let finished = false;
    let stop: (() => void) | undefined;
    listen<RemovalProgress>("removal-progress", (event) => setRemovalProgress(event.payload))
      .then((unlisten) => (finished ? unlisten() : (stop = unlisten)))
      .catch(() => undefined);
    return () => {
      finished = true;
      stop?.();
    };
  }, [removing]);

  useEffect(() => {
    setPreview(null);
    refresh();
  }, [refresh]);

  const cleared = preview?.filter((item) => !item.blockedReason) ?? [];
  const deleting = cleared.filter((item) => item.disposal === "delete");
  const trashing = cleared.filter((item) => item.disposal === "trash");
  const locked = preview?.filter((item) => item.needsLicence) ?? [];
  const blocked = preview?.filter((item) => item.blockedReason && !item.needsLicence) ?? [];
  const openApps = [...new Set(blocked.map((item) => item.runningApp).filter((name): name is string => !!name))];
  const sum = (items: RemovalPreviewItem[]) => items.reduce((total, item) => total + item.bytes, 0);
  const freedNow = sum(deleting);
  const trashedLater = sum(trashing);
  // The amount leads: it is what the user came for. The item count sits beneath. "Free up"
  // is only said of space that comes back at once.
  const title = !preview
    ? `Remove ${formatCount(paths.length, "item")}?`
    : cleared.length === 0
      ? locked.length > 0
        ? allowanceText(licence)
        : "Nothing here can be removed right now"
      : freedNow + trashedLater === 0
        ? `Remove ${formatCount(cleared.length, "item")}?`
        : trashedLater === 0
          ? `Free up ${formatBytes(freedNow)}?`
          : freedNow === 0
            ? `Move ${formatBytes(trashedLater)} to the Trash?`
            : `Remove ${formatBytes(freedNow + trashedLater)}?`;

  async function quit(name: string) {
    setQuitting(name);
    setError(null);
    try {
      await api.quitApp(name);
      // Give the app a moment to close before checking again.
      await new Promise((resolve) => setTimeout(resolve, 1500));
      await refresh();
    } catch (quitError) {
      setError(String(quitError));
    } finally {
      setQuitting(null);
    }
  }

  async function remove() {
    setRemovalProgress(null);
    setRemoving(true);
    setError(null);
    try {
      const result = await api.removeItems(
        cleared.map((item) => item.path),
        alwaysTrash,
      );
      setReport(result);
      onRemoved(result);
    } catch (removeError) {
      setError(String(removeError));
    } finally {
      setRemoving(false);
    }
  }

  /** One item: its plain name over its path, with its size (or why it is skipped) on the right. */
  const line = (path: string, status: string, skipped = false) => {
    const detail = details.get(path);
    const itemName = detail && itemTitle(detail, home);
    // "Claude · App cache": the app alone repeats when an app has several caches.
    const name = !itemName
      ? (path.split("/").pop() ?? path)
      : itemName.primary === detail.explanation.title
        ? itemName.primary
        : `${itemName.primary} · ${itemName.secondary}`;
    return (
      <li key={path} className={skipped ? "skipped" : ""}>
        <span className="line-text">
          <span className="line-name">{name}</span>
          <span className="line-path path-text" title={path}>
            {displayPath(path, home)}
          </span>
        </span>
        <span className="line-status">{status}</span>
      </li>
    );
  };

  const nothingRemoved = report !== null && report.freedBytes === 0 && report.trashedBytes === 0;

  return (
    <dialog
      ref={dialog}
      className="review-sheet"
      aria-labelledby="review-title"
      onClose={onClose}
      onCancel={(event) => removing && event.preventDefault()}
      onClick={(event) => {
        // A click on the dimmed page behind lands on the dialog element, outside its box.
        const box = event.currentTarget.getBoundingClientRect();
        const inside =
          event.clientX >= box.left && event.clientX <= box.right && event.clientY >= box.top && event.clientY <= box.bottom;
        if (event.target === event.currentTarget && !inside && !removing) onClose();
      }}
    >
      <button className="icon-button sheet-close" aria-label="Close" onClick={onClose} disabled={removing}>
        <X size={16} />
      </button>
      {report ? (
        <div className="done">
          {!nothingRemoved && <CheckCircle2 size={40} className="done-icon" aria-hidden="true" />}
          <h2 id="review-title" className="done-title">
            {nothingRemoved
              ? "Nothing was removed"
              : report.freedBytes > 0
                ? `${formatBytes(report.freedBytes)} freed`
                : "Moved to the Trash"}
          </h2>
          {report.freedBytes > 0 && roomFor(report.freedBytes) && <p className="done-sub">That's {roomFor(report.freedBytes)}.</p>}
          {report.trashedBytes > 0 && (
            <p className="done-sub">
              {formatBytes(report.trashedBytes)} is in the Trash — empty it to get that space back, or drag anything back
              out if you change your mind.
            </p>
          )}
          {report.skipped.length > 0 && (
            <section className="done-skipped">
              <h3 className="review-group">
                {nothingRemoved ? "Why" : `${formatCount(report.skipped.length, "item")} skipped`}{" "}
                <span>· nothing happened to {report.skipped.length === 1 ? "it" : "these"}</span>
              </h3>
              <ul className="review-lines">{report.skipped.map((item) => line(item.path, item.reason, true))}</ul>
            </section>
          )}
          {report.logError && <p className="inline-error">Stopped early: History couldn't be updated: {report.logError}</p>}
          <button className="button button-primary button-large" onClick={onClose} autoFocus>
            Done
          </button>
        </div>
      ) : (
        <>
          <div>
            <h2 id="review-title" className="sheet-title">
              {title}
            </h2>
            {cleared.length > 0 && preview && (
              <p className="sheet-sub">
                {cleared.length === preview.length
                  ? formatCount(cleared.length, "item")
                  : `${cleared.length.toLocaleString()} of ${formatCount(preview.length, "item")}`}
              </p>
            )}
          </div>
          {!preview ? (
            <p className="empty-note">Checking each item…</p>
          ) : (
            <div className="review-groups">
              {openApps.map((name) => (
                <div key={name} className="quit-row">
                  <p>
                    <b>{name} is open.</b> Quit it to include its{" "}
                    {formatBytes(sum(blocked.filter((item) => item.runningApp === name)))}.
                  </p>
                  <button className="button button-quiet" onClick={() => quit(name)} disabled={quitting !== null}>
                    {quitting === name ? "Quitting…" : `Quit ${name}`}
                  </button>
                </div>
              ))}
              {deleting.length > 0 && (
                <section>
                  <h3 className="review-group">
                    Will be deleted <span>· rebuilds itself when needed</span>
                  </h3>
                  <ul className="review-lines">{deleting.map((item) => line(item.path, formatBytes(item.bytes)))}</ul>
                </section>
              )}
              {trashing.length > 0 && (
                <section>
                  <h3 className="review-group">
                    Will move to the Trash <span>· you can get it back until you empty the Trash</span>
                  </h3>
                  <ul className="review-lines">{trashing.map((item) => line(item.path, formatBytes(item.bytes)))}</ul>
                </section>
              )}
              {blocked.length > 0 && (
                <section>
                  <h3 className="review-group">
                    Will be skipped <span>· nothing happens to these</span>
                  </h3>
                  <ul className="review-lines">{blocked.map((item) => line(item.path, item.blockedReason ?? "", true))}</ul>
                </section>
              )}
            </div>
          )}
          {/* Outside the scrolling list, so what the free version leaves out is always in view. */}
          {locked.length > 0 && (
            <div className="notice neutral">
              <p>
                <b>
                  {formatCount(locked.length, cleared.length > 0 ? "more item" : "item")} ({formatBytes(sum(locked))})
                </b>{" "}
                {locked.length === 1 ? "needs" : "need"} the full version. Nothing happens to{" "}
                {locked.length === 1 ? "it" : "them"} now.
              </p>
              {cleared.length > 0 && (
                <button className="button button-quiet" onClick={onUnlock}>
                  {GET_FULL_VERSION}
                </button>
              )}
            </div>
          )}
          {(!preview || cleared.length > 0) && (
            <label className="trash-option">
              <input
                type="checkbox"
                checked={alwaysTrash}
                disabled={removing}
                onChange={(event) => setAlwaysTrash(event.target.checked)}
              />
              Move everything to the Trash instead, so I can undo it
            </label>
          )}
          {error && <p className="inline-error">{error}</p>}
          {removing && (
            <div className="removal-progress" aria-live="polite">
              <div
                className="removal-meter"
                role="progressbar"
                aria-valuemin={0}
                aria-valuemax={removalProgress?.total ?? cleared.length}
                aria-valuenow={removalProgress?.done ?? 0}
              >
                <div
                  className="removal-meter-fill"
                  style={{ transform: `scaleX(${removalProgress ? removalProgress.done / Math.max(removalProgress.total, 1) : 0})` }}
                />
              </div>
              <p className="removal-status">
                {removalProgress
                  ? `Removing ${removalProgress.done + 1} of ${removalProgress.total}: ${displayPath(removalProgress.path, home)}`
                  : "Starting…"}
              </p>
            </div>
          )}
          {cleared.length > 0 && (
            <div className="sheet-totals">
              {freedNow > 0 && (
                <span>
                  Frees now <b>{formatBytes(freedNow)}</b>
                </span>
              )}
              {trashedLater > 0 && (
                <span>
                  After emptying the Trash <b>{formatBytes(trashedLater)}</b>
                </span>
              )}
            </div>
          )}
          <div className="sheet-actions">
            {preview && cleared.length === 0 ? (
              <>
                <button className="button button-quiet" onClick={onClose}>
                  {locked.length > 0 ? "Not now" : "Close"}
                </button>
                {locked.length > 0 && (
                  <button className="button button-primary" onClick={onUnlock}>
                    {GET_FULL_VERSION}
                  </button>
                )}
              </>
            ) : (
              <>
                <button className="button button-quiet" onClick={onClose} disabled={removing}>
                  Cancel
                </button>
                <button className="button button-danger" onClick={remove} disabled={removing || !preview}>
                  {removing ? "Removing…" : `Remove ${formatCount(preview ? cleared.length : paths.length, "item")}`}
                </button>
              </>
            )}
          </div>
        </>
      )}
    </dialog>
  );
}
