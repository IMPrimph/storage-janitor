import { windowsPC } from "../platform";
import { useEffect, useState } from "react";
import { api, type LiveProgress } from "../api";
import { formatBytes } from "../format";

/**
 * Live scan progress. `expectedBytes` is the Data volume's used space, so the bar
 * can show how far through the disk we are; it holds short of full until done
 * because protected folders never get counted.
 */
export function Scanning({ expectedBytes, onCancel }: { expectedBytes: number; onCancel: () => void }) {
  const [progress, setProgress] = useState<LiveProgress>({ files: 0, bytes: 0, current: "", found: [] });
  const [cancelling, setCancelling] = useState(false);

  useEffect(() => {
    const timer = setInterval(async () => setProgress(await api.scanProgress()), 200);
    return () => clearInterval(timer);
  }, []);

  const fraction = expectedBytes > 0 ? Math.min(progress.bytes / expectedBytes, 0.97) : 0;

  return (
    <main className="scanning" data-tauri-drag-region>
      <div className="scanning-card">
        <h1 className="scanning-title">Reading your disk…</h1>
        <div
          className="scan-meter"
          role="progressbar"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={Math.round(fraction * 100)}
        >
          <div className="scan-meter-fill" style={{ transform: `scaleX(${fraction})` }} />
        </div>
        <p className="scan-figures">
          <span>{progress.files.toLocaleString()} files</span>
          <span>{formatBytes(progress.bytes)} sorted</span>
        </p>
        <p className="scan-current">{progress.current ? `Reading ${progress.current}…` : "Starting…"}</p>
        {progress.found.length > 0 && (
          <div className="scan-found">
            <h2 className="scan-found-title">Found so far</h2>
            <ul>
              {/* Two areas can share a name (Library at the top of the disk and in your home), so the name alone is no key. */}
              {progress.found.map(([name, bytes], index) => (
                <li key={`${index}-${name}`}>
                  <span className="scan-found-name">{name}</span>
                  <span className="scan-found-bar" aria-hidden="true">
                    <span style={{ width: `${Math.max((bytes / progress.found[0][1]) * 100, 2)}%` }} />
                  </span>
                  <span className="size-cell">{formatBytes(bytes)}</span>
                </li>
              ))}
            </ul>
          </div>
        )}
        <p className="scan-hint">{windowsPC ? "You can stop and explore what’s been measured so far." : "Usually under a minute. Nothing is changed while we look."}</p>
        <button
          className="button button-quiet"
          disabled={cancelling}
          onClick={() => {
            setCancelling(true);
            onCancel();
          }}
        >
          {cancelling ? "Stopping…" : "Stop and show what's found"}
        </button>
      </div>
    </main>
  );
}
