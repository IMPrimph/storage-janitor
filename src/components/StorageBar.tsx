import { windowsPC } from "../platform";
import { systemDataSize, type Segment } from "../segments";
import { formatBytes } from "../format";
import { roomStyle } from "../rooms";

/**
 * The whole disk as one row of room labels, each as wide as the space it takes.
 * A bracket above the System Data rooms names what macOS lumps together; space that
 * hasn't been checked stays outside it.
 */
export function StorageBar({
  segments,
  totalBytes,
  onOpen,
}: {
  segments: Segment[];
  totalBytes: number;
  onOpen: (segment: Segment) => void;
}) {
  if (totalBytes <= 0) return null;
  const share = (bytes: number) => (bytes / totalBytes) * 100;

  const systemStart = segments.findIndex((segment) => segment.systemData);
  const systemSegments = segments.filter((segment) => segment.systemData);
  const systemBytes = systemSegments.reduce((sum, segment) => sum + segment.bytes, 0);
  const systemSize = systemDataSize(segments);
  // Blocks too narrow to carry their own label get named underneath instead.
  const unlabelled = segments.filter((segment) => segment.kind !== "free" && share(segment.bytes) <= 9);
  const bracketLeft = segments.slice(0, Math.max(systemStart, 0)).reduce((sum, segment) => sum + share(segment.bytes), 0);

  return (
    <div className="storage-bar">
      <div className="bracket-rail" aria-hidden={!systemSize}>
        {systemSize && (
          <div
            className="bracket"
            style={{ left: `${bracketLeft}%`, width: `${share(systemBytes)}%` }}
          >
            <span className="bracket-label">
              What macOS calls System Data · {systemSize}
            </span>
          </div>
        )}
      </div>
      <div className="bar-row" role="group" aria-label="What's on the disk">
        {segments.map((segment) => {
          const style = roomStyle(segment.id);
          const width = share(segment.bytes);
          const clickable = segment.kind === "category" || (!windowsPC && segment.kind === "not_visible");
          const className = `bar-block bar-${segment.kind}${width > 9 ? " labelled" : ""}`;
          const label = `${segment.name}, ${formatBytes(segment.bytes)}`;
          const content = width > 9 && (
            <>
              <span className="bar-name">{segment.name}</span>
              <span className="bar-size">{formatBytes(segment.bytes)}</span>
            </>
          );
          const blockStyle =
            segment.kind === "free" || segment.kind === "not_visible"
              ? { width: `${width}%` }
              : { width: `${width}%`, background: style.color, color: style.ink };
          return clickable ? (
            <button
              key={segment.id}
              className={className}
              style={blockStyle}
              title={label}
              aria-label={label}
              onClick={() => onOpen(segment)}
            >
              {content}
            </button>
          ) : (
            <div key={segment.id} role="img" className={className} style={blockStyle} title={label} aria-label={label}>
              {content}
            </div>
          );
        })}
      </div>
      {unlabelled.length > 0 && (
        <ul className="bar-legend">
          {unlabelled.map((segment) => (
            <li key={segment.id}>
              <span
                className={`legend-chip bar-${segment.kind}`}
                style={segment.kind === "not_visible" ? undefined : { background: roomStyle(segment.id).color }}
                aria-hidden="true"
              />
              {segment.name} <span className="legend-size">{formatBytes(segment.bytes)}</span>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
