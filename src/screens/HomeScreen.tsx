import { useState } from "react";
import { ChevronRight, Lock } from "lucide-react";
import type { Fix, Home, Licence, Recommendation } from "../api";
import { FixList } from "../components/Fixes";
import { formatBytes, formatCount, itemTitle } from "../format";
import { allowanceText, GET_FULL_VERSION } from "../pricing";

/**
 * The one job: free up space. A headline number with one button (safe items
 * pre-selected), then a short list of suggestions, each one sentence and one action.
 */
export function HomeScreen({
  home,
  onFreeSafe,
  onReviewSafe,
  onOpenRecommendation,
  onAllowAccess,
  licence,
  onUnlock,
  fixes,
  onOpenFix,
  onFreePaths,
  homePath,
  systemDataSize,
  onOpenSystemData,
}: {
  /** What macOS calls System Data ("at least 53.4 GB"); null when there is none to show. */
  systemDataSize: string | null;
  onOpenSystemData: () => void;
  /** The user's home folder, for showing names. */
  homePath: string;
  fixes: Fix[];
  onOpenFix: (fix: Fix) => void;
  /** Opens the removal sheet for these paths. */
  onFreePaths: (paths: string[]) => void;
  home: Home;
  licence: Licence;
  onUnlock: () => void;
  onFreeSafe: () => void;
  onReviewSafe: () => void;
  onOpenRecommendation: (recommendation: Recommendation) => void;
  onAllowAccess: () => void;
}) {
  const usedShare = home.totalBytes > 0 ? home.usedBytes / home.totalBytes : 0;
  // The same test as the background warning: what Finder calls available, free now plus what macOS clears by itself.
  const availableBytes = home.freeBytes + home.purgeableBytes;
  const lowDisk = home.totalBytes > 0 && availableBytes / home.totalBytes < 0.1;
  // Unread space isn't something the user can free, so it's a note, not a suggestion.
  const accessNote = home.recommendations.find((recommendation) => recommendation.action === "allowAccess");
  const suggestions = home.recommendations.filter((recommendation) => recommendation !== accessNote);
  // What the main button will really free, as the removal sheet will say it: the backend plans both.
  const freeNow = home.freeNowBytes;
  const limited = home.overFreeLimitBytes > 0;

  return (
    <div className="home">
      {lowDisk && (
        <div className="notice low-disk" role="alert">
          <p>
            <b>Your Mac is almost full — {formatBytes(availableBytes)} available.</b> macOS and apps slow down or stop saving
            when space runs out. Start with what's safe to delete below.
          </p>
        </div>
      )}
      <section className="disk-line" aria-label="Disk">
        <div className="disk-line-text">
          <span>
            <b>{formatBytes(home.freeBytes)} free</b> of {formatBytes(home.totalBytes)}
          </span>
          {home.purgeableBytes > 0 && (
            <span className="disk-line-note">+ {formatBytes(home.purgeableBytes)} macOS frees on its own when needed</span>
          )}
        </div>
        <div className={`disk-meter${lowDisk ? " low" : ""}`} aria-hidden="true">
          <div className="disk-meter-used" style={{ width: `${usedShare * 100}%` }} />
        </div>
      </section>

      <section className="hero">
        {home.safeBytes > 0 ? (
          <>
            <h1 className="hero-heading">
              <span className="hero-figure">{formatBytes(home.safeBytes)}</span>
              <span className="hero-unit">safe to delete right now</span>
            </h1>
            <p className="hero-lead">
              Caches, logs and build files in {formatCount(home.safe.length, "place")}. Apps rebuild them when they need
              them, so nothing of yours is lost.
            </p>
            <div className="hero-actions">
              {freeNow > 0 && (
                <button className="button button-primary button-large" onClick={onFreeSafe}>
                  Free up {formatBytes(freeNow)}
                </button>
              )}
              {limited && (
                <button className={`button button-large ${freeNow > 0 ? "button-quiet" : "button-primary"}`} onClick={onUnlock}>
                  {GET_FULL_VERSION}
                </button>
              )}
              <button className="button button-quiet button-large" onClick={onReviewSafe}>
                See what's included
              </button>
            </div>
            {licence.allowanceLeft !== null && (
              <p className="hero-note">
                {allowanceText(licence)}
                {limited && ` The full version frees all ${formatBytes(home.safeBytes)}.`}
              </p>
            )}
          </>
        ) : (
          <>
            <h1 className="hero-heading">
              <span className="hero-unit">Nothing safe to delete right now</span>
            </h1>
            <p className="hero-lead">There are no caches worth removing. The suggestions below can still free space.</p>
          </>
        )}
        {systemDataSize && (
          <p className="hero-note">
            {/* Measured from the files, so it is close to, not equal to, the figure in System Settings. */}
            {systemDataSize.startsWith("at least") ? `At${systemDataSize.slice(2)}` : `About ${systemDataSize}`} is what macOS
            calls System Data.{" "}
            <button className="link-button" onClick={onOpenSystemData}>
              See what's in it ›
            </button>
          </p>
        )}
      </section>

      {accessNote && (
        <div className="notice">
          <Lock size={18} aria-hidden="true" />
          <p>
            <b>{formatBytes(accessNote.bytes)} not checked yet.</b> {accessNote.detail}
          </p>
          <button className="button button-quiet" onClick={onAllowAccess}>
            Allow access
          </button>
        </div>
      )}

      <FixList fixes={fixes} onOpen={onOpenFix} onUnlock={onUnlock} />

      {suggestions.length > 0 && (
        <section aria-labelledby="suggestions-title">
          <h2 id="suggestions-title" className="section-title">
            More you could free
          </h2>
          <ul className="suggestion-list">
            {suggestions.map((recommendation) => (
              <li key={recommendation.id}>
                <button className="suggestion" onClick={() => onOpenRecommendation(recommendation)}>
                  <span className="suggestion-text">
                    <span className="suggestion-title">{recommendation.title}</span>
                    <span className="suggestion-detail">{recommendation.detail}</span>
                  </span>
                  <span className="suggestion-size">{formatBytes(recommendation.bytes)}</span>
                  <span className="suggestion-action">
                    {recommendation.locked ? "Full version" : "Review"}
                    <ChevronRight size={15} aria-hidden="true" />
                  </span>
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}

      {home.shrinkable.length > 0 && (
        <section aria-labelledby="shrinkable-title">
          <h2 id="shrinkable-title" className="section-title">
            Big, and only you can make them smaller
          </h2>
          <p className="section-note">StorageJanitor never removes these. Each one says how to shrink it yourself.</p>
          <ul className="shrinkable-list">
            {home.shrinkable.map((item) => (
              <li key={item.path}>
                <span className="item-text">
                  <span className="item-name">{itemTitle(item, homePath).primary}</span>
                  <span className="item-meta">{item.explanation.why}</span>
                </span>
                <span className="size-cell">{formatBytes(item.bytes)}</span>
              </li>
            ))}
          </ul>
        </section>
      )}

      {home.safe.length > 0 && <TargetFinder home={home} suggestions={suggestions} fixes={fixes} onFreePaths={onFreePaths} />}
    </div>
  );
}

const GIGABYTE = 1_000_000_000;

/**
 * "I need 25 GB for an update": picks the fewest safe items that reach the amount, or
 * says how far the safe items go and where the rest could come from.
 */
function TargetFinder({
  home,
  suggestions,
  fixes,
  onFreePaths,
}: {
  home: Home;
  suggestions: Recommendation[];
  fixes: Fix[];
  onFreePaths: (paths: string[]) => void;
}) {
  const [amount, setAmount] = useState("");
  const [shortfall, setShortfall] = useState<number | null>(null);
  const target = Number(amount) * GIGABYTE;

  function find() {
    // `home.safe` is largest first, so taking from the front reaches the target with the fewest items.
    let reached = 0;
    const picked: string[] = [];
    for (const item of home.safe) {
      if (reached >= target) break;
      picked.push(item.path);
      reached += item.bytes;
    }
    if (reached >= target) {
      setShortfall(null);
      onFreePaths(picked);
    } else {
      setShortfall(target - reached);
    }
  }

  const elsewhere = [
    ...fixes.filter((fix) => fix.removes).map((fix) => fix.title),
    ...suggestions.map((suggestion) => `${suggestion.title} (${formatBytes(suggestion.bytes)})`),
  ].slice(0, 3);

  return (
    <section className="target-finder" aria-labelledby="target-title">
      <h2 id="target-title" className="section-title">
        Need a specific amount?
      </h2>
      <form
        className="target-form"
        onSubmit={(event) => {
          event.preventDefault();
          find();
        }}
      >
        <label>
          For a macOS update or a big download, I need
          <input
            type="number"
            min="1"
            step="1"
            inputMode="numeric"
            value={amount}
            onChange={(event) => {
              setAmount(event.target.value);
              setShortfall(null);
            }}
            aria-label="Gigabytes needed"
          />
          GB
        </label>
        <button className="button button-quiet" disabled={!(target > 0)}>
          Find it
        </button>
      </form>
      {shortfall !== null && (
        <p className="target-note" role="status">
          The safe items give you {formatBytes(home.safeBytes)}, which leaves {formatBytes(shortfall)} to find.
          {elsewhere.length > 0 && <> The quickest places to look next: {elsewhere.join("; ")}.</>}{" "}
          <button className="link-button" onClick={() => onFreePaths(home.safe.map((item) => item.path))}>
            Free the safe {formatBytes(home.safeBytes)} first
          </button>
        </p>
      )}
    </section>
  );
}
