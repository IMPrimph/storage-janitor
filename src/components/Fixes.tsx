import { windowsPC } from "../platform";
import { useEffect, useRef, useState } from "react";
import { ChevronRight, X } from "lucide-react";
import { api, type Fix, type FixReport } from "../api";
import { formatBytes } from "../format";

/** Space that isn't a file to tick: snapshots, the Spotlight index, swap. */
export function FixList({ fixes, onOpen }: { fixes: Fix[]; onOpen: (fix: Fix) => void }) {
  if (fixes.length === 0) return null;
  return (
    <section aria-labelledby="fixes-title">
      <h2 id="fixes-title" className="section-title">
        {windowsPC ? "Windows cleanup tools" : "Space macOS uses without showing you"}
      </h2>
      <ul className="suggestion-list">
        {fixes.map((fix) => {
          const content = (
            <>
              <span className="suggestion-text">
                <span className="suggestion-title">{fix.title}</span>
                <span className="suggestion-detail">{fix.detail}</span>
              </span>
              <span className="suggestion-size">{fix.bytes === null ? "" : formatBytes(fix.bytes)}</span>
              <span className="suggestion-action">
                {fix.action !== null && (
                  <>
                    {fix.action}
                    <ChevronRight size={15} aria-hidden="true" />
                  </>
                )}
              </span>
            </>
          );
          return (
            <li key={fix.id}>
              {fix.action === null ? (
                <div className="suggestion static">{content}</div>
              ) : (
                <button className="suggestion" onClick={() => onOpen(fix)}>
                  {content}
                </button>
              )}
            </li>
          );
        })}
      </ul>
    </section>
  );
}

/** One Terminal command with a Copy button. */
function CommandLine({ command }: { command: string }) {
  const [copied, setCopied] = useState(false);
  async function copy() {
    try {
      await navigator.clipboard.writeText(command);
      setCopied(true);
      setTimeout(() => setCopied(false), 2000);
    } catch {
      setCopied(false);
    }
  }
  return (
    <li>
      <code>{command}</code>
      <button className="button button-quiet" onClick={copy}>
        {copied ? "Copied" : "Copy"}
      </button>
    </li>
  );
}

/**
 * Says what a fix will do, then does it and reports what came back. A fix the app can't carry
 * out itself (macOS keeps the Spotlight index from apps) shows the Terminal commands instead.
 */
export function FixSheet({ fix, onClose, onDone }: { fix: Fix; onClose: () => void; onDone: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [running, setRunning] = useState(false);
  const [report, setReport] = useState<FixReport | null>(null);
  const [error, setError] = useState<string | null>(null);
  const byHand = fix.commands.length > 0;

  useEffect(() => {
    dialog.current?.showModal();
  }, []);

  async function run() {
    setRunning(true);
    setError(null);
    try {
      setReport(await api.runFix(fix.id));
      onDone();
    } catch (fixError) {
      setError(String(fixError));
    } finally {
      setRunning(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="review-sheet fix-sheet"
      aria-labelledby="fix-title"
      onClose={onClose}
      onCancel={(event) => running && event.preventDefault()}
    >
      <button className="icon-button sheet-close" aria-label="Close" onClick={onClose} disabled={running}>
        <X size={16} />
      </button>
      <h2 id="fix-title" className="sheet-title">
        {fix.title}
      </h2>
      {report ? (
        <>
          <p className="sheet-text">
            {fix.removes && <b>{report.freedBytes > 0 ? `${formatBytes(report.freedBytes)} came back.` : "Done."} </b>}
            {report.message}
          </p>
          {report.logError && <p className="inline-error">Done, but History couldn't be updated: {report.logError}</p>}
          <div className="sheet-actions">
            <button className="button button-primary" onClick={onClose}>
              Done
            </button>
          </div>
        </>
      ) : (
        <>
          <p className="sheet-text">{fix.detail}</p>
          {byHand && (
            <ol className="fix-commands" aria-label="Commands to run in Terminal">
              {fix.commands.map((command) => (
                <CommandLine key={command} command={command} />
              ))}
            </ol>
          )}
          <p className="sheet-text">
            <b>{byHand ? "In Terminal:" : "What happens:"}</b> {fix.consequence}
          </p>
          {fix.needsPassword && (
            <p className="sheet-text">{byHand ? "Terminal will ask for your Mac's password." : "macOS will ask for your password to do this."}</p>
          )}
          {error && (
            <p className="inline-error" role="alert">
              {error}
            </p>
          )}
          <div className="sheet-actions">
            {byHand ? (
              <button className="button button-primary" onClick={onClose}>
                Done
              </button>
            ) : (
              <>
                <button className="button button-quiet" onClick={onClose} disabled={running}>
                  Cancel
                </button>
                <button className={`button ${fix.removes ? "button-danger" : "button-primary"}`} onClick={run} disabled={running}>
                  {running ? "Working…" : fix.action}
                </button>
              </>
            )}
          </div>
        </>
      )}
    </dialog>
  );
}
