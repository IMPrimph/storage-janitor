import { binName } from "../platform";
import { useEffect, useState } from "react";
import { api, type AuditEntry } from "../api";
import { displayPath, formatBytes, formatCount, formatDateTime } from "../format";

interface Receipt {
  operationId: string;
  timestamp: string;
  trigger: string;
  entries: AuditEntry[];
  freed: number;
  trashed: number;
}

/** Every removal, grouped into receipts (one per Remove), newest first. */
export function HistoryScreen({ home, refreshKey }: { home: string; refreshKey: number }) {
  const [entries, setEntries] = useState<AuditEntry[] | null>(null);

  useEffect(() => {
    api.history().then(setEntries);
  }, [refreshKey]);

  if (!entries) return <p className="empty-note">Loading history…</p>;
  if (entries.length === 0) {
    return (
      <div className="history">
        <h1 className="list-title">History</h1>
        <p className="empty-note">Nothing removed yet. Everything you remove is listed here, with where it was.</p>
      </div>
    );
  }

  const receipts: Receipt[] = [];
  for (const entry of entries) {
    let receipt = receipts.find((candidate) => candidate.operationId === entry.operationId);
    if (!receipt) {
      receipt = {
        operationId: entry.operationId,
        timestamp: entry.timestamp,
        trigger: entry.trigger,
        entries: [],
        freed: 0,
        trashed: 0,
      };
      receipts.push(receipt);
    }
    receipt.entries.push(entry);
    if (entry.status === "trashed") receipt.trashed += entry.bytesFreed;
    else receipt.freed += entry.bytesFreed;
  }

  return (
    <div className="history">
      <h1 className="list-title">History</h1>
      {receipts.map((receipt) => (
        <section key={receipt.operationId} className="receipt">
          <header className="receipt-head">
            <span className="receipt-date">{formatDateTime(receipt.timestamp)}</span>
            <span className={`receipt-total${receipt.freed + receipt.trashed > 0 ? "" : " nothing"}`}>
              {receipt.freed > 0
                ? `Freed ${formatBytes(receipt.freed)}`
                : receipt.trashed > 0
                  ? `${formatBytes(receipt.trashed)} to the ${binName}`
                  : receipt.entries.some((entry) => entry.status === "uninstalled") ? "Uninstalled" : "Nothing removed"}
            </span>
          </header>
          <p className="receipt-sub">
            {receipt.trigger} · {formatCount(receipt.entries.length, "item")}
            {receipt.trashed > 0 && receipt.freed > 0 && ` · ${formatBytes(receipt.trashed)} moved to the ${binName}`}
          </p>
          <ul className="receipt-lines">
            {receipt.entries.map((entry, index) => {
              const removed = entry.status === "deleted" || entry.status === "trashed" || entry.status === "uninstalled";
              return (
                <li key={`${entry.path}-${index}`} className={removed ? "" : "skipped"}>
                  <span className="path-text">{displayPath(entry.path, home)}</span>
                  <span className="receipt-status">{entry.status === "uninstalled" ? "Uninstalled" : entry.status === "trashed"
                      ? `To ${binName} · ${formatBytes(entry.bytesFreed)}`
                      : removed
                        ? formatBytes(entry.bytesFreed)
                        : describeStatus(entry.status)}</span>
                </li>
              );
            })}
          </ul>
        </section>
      ))}
    </div>
  );
}

function describeStatus(status: string): string {
  if (status.startsWith("rejected:AppRunning")) return "Skipped: app was running";
  if (status.startsWith("rejected")) return "Skipped: not safe";
  if (status.startsWith("failed")) return "Couldn't remove";
  return status;
}
