import { useEffect, useMemo, useRef, useState } from "react";
import { ArrowLeft } from "lucide-react";
import { api, type BoxDetail, type Verdict } from "../api";
import { isSelectable, ItemList } from "../components/ItemList";
import { VERDICT_LABEL, VerdictChip } from "../components/Verdict";
import { formatBytes, formatCount } from "../format";
import { roomStyle } from "../rooms";

type Filter = "all" | Verdict;
/** Lists longer than this get a search field. */
const SEARCH_FROM = 8;

/** A titled list of items (one category, or one suggestion) with checkboxes. */
export function ListScreen({
  title,
  description,
  categoryId,
  items: givenItems,
  selection,
  onToggle,
  onSelect,
  onBack,
  home,
  dataVersion,
  onExclude,
}: {
  /** Changes whenever something was removed, so a category is read again. */
  dataVersion: number;
  /** Suggestion lists only: stop suggesting an item. */
  onExclude?: (item: BoxDetail) => void;
  title: string;
  description: string;
  /** Load this category's items; otherwise `items` is shown. */
  categoryId?: string;
  items?: BoxDetail[];
  selection: Map<string, BoxDetail>;
  onToggle: (item: BoxDetail) => void;
  onSelect: (items: BoxDetail[], selected: boolean) => void;
  onBack: () => void;
  home: string;
}) {
  const [loaded, setLoaded] = useState<{ items: BoxDetail[]; moreCount: number; moreBytes: number } | null>(null);
  const [filter, setFilter] = useState<Filter>("all");
  const [search, setSearch] = useState("");
  const heading = useRef<HTMLHeadingElement>(null);

  // Move focus to the new screen's heading, so keyboard and VoiceOver users land on it.
  useEffect(() => {
    heading.current?.focus();
  }, []);

  // Read again after every removal; the old rows stay up until the new ones arrive.
  useEffect(() => {
    let active = true;
    if (categoryId) {
      api.category(categoryId).then(
        (detail) => active && setLoaded({ items: detail?.boxes ?? [], moreCount: detail?.moreCount ?? 0, moreBytes: detail?.moreBytes ?? 0 }),
      );
    } else {
      setLoaded({ items: givenItems ?? [], moreCount: 0, moreBytes: 0 });
    }
    return () => {
      active = false;
    };
  }, [categoryId, givenItems, dataVersion]);

  const items = loaded?.items ?? [];
  const counts = useMemo(() => {
    const tally: Record<Verdict, number> = { safe: 0, review: 0, keep: 0 };
    items.forEach((item) => (tally[item.explanation.verdict] += 1));
    return tally;
  }, [items]);
  const verdicts = (Object.keys(counts) as Verdict[]).filter((verdict) => counts[verdict] > 0);
  // A list with one verdict has no chips: it is "filtered" to that verdict already. A
  // filter whose items were all removed falls back to everything.
  const shownVerdict = verdicts.length === 1 ? verdicts[0] : filter !== "all" && counts[filter] > 0 ? filter : null;
  const wanted = search.trim().toLowerCase();
  const shown = items.filter(
    (item) =>
      (shownVerdict === null || item.explanation.verdict === shownVerdict) &&
      (wanted === "" || `${item.name} ${item.explanation.title} ${item.path}`.toLowerCase().includes(wanted)),
  );
  const unselected = shown.filter((item) => isSelectable(item) && !selection.has(item.path));
  // One click never queues Check first items, unless the list is showing only those.
  const offered = shownVerdict === "review" ? unselected : unselected.filter((item) => item.explanation.verdict === "safe");
  const offeredBytes = offered.reduce((sum, item) => sum + item.bytes, 0);
  const total = items.reduce((sum, item) => sum + item.bytes, 0);
  const style = categoryId ? roomStyle(categoryId) : null;
  const Icon = style?.icon;

  return (
    <div className="list-screen">
      <button className="back-link" onClick={onBack}>
        <ArrowLeft size={15} aria-hidden="true" /> Back
      </button>
      <header className="list-head">
        {style && Icon && (
          <span className="category-chip large" style={{ background: style.color, color: style.ink }} aria-hidden="true">
            <Icon size={20} strokeWidth={2.25} />
          </span>
        )}
        <div>
          <h1 className="list-title" tabIndex={-1} ref={heading}>
            {title} <span>{formatBytes(total)}</span>
          </h1>
          <p className="list-description">{description}</p>
        </div>
      </header>

      {!loaded ? (
        <p className="empty-note">Loading…</p>
      ) : items.length === 0 ? (
        <p className="empty-note">Nothing here any more.</p>
      ) : (
        <>
          <div className="list-toolbar">
            {verdicts.length > 1 ? (
              <div className="filter-row" role="group" aria-label="Filter">
                {(["all", "safe", "review", "keep"] as Filter[]).map((option) => {
                  const count = option === "all" ? items.length : counts[option];
                  if (option !== "all" && count === 0) return null;
                  return (
                    <button
                      key={option}
                      aria-pressed={(shownVerdict ?? "all") === option}
                      className={`filter-chip${(shownVerdict ?? "all") === option ? " active" : ""}`}
                      onClick={() => setFilter(option)}
                    >
                      {option === "all" ? "All" : VERDICT_LABEL[option]}
                      <span className="filter-count">{count}</span>
                    </button>
                  );
                })}
              </div>
            ) : (
              <p className="list-verdict">
                <VerdictChip verdict={verdicts[0]} /> · all {formatCount(items.length, "item")}
              </p>
            )}
            {/* Short lists are read at a glance; a long one needs finding in. */}
            {/* It stays while a search is on, even if removals shorten the list: it is the only way to clear it. */}
            {(items.length > SEARCH_FROM || search !== "") && (
              <input
                type="search"
                className="list-search"
                placeholder="Find by name or folder"
                aria-label="Find in this list"
                value={search}
                onChange={(event) => setSearch(event.target.value)}
              />
            )}
            {/* Deselecting lives in the selection bar, so this only ever selects. */}
            {offered.length > 0 && (
              <button className="button button-quiet" onClick={() => onSelect(offered, true)}>
                {shownVerdict === "review"
                  ? `Select all ${offered.length.toLocaleString()}`
                  : offered.length === 1
                    ? "Select the safe one"
                    : `Select the ${offered.length.toLocaleString()} safe ones`}{" "}
                ({formatBytes(offeredBytes)})
              </button>
            )}
          </div>
          {shown.length === 0 && <p className="empty-note">Nothing here matches “{search.trim()}”.</p>}
          <ItemList
            items={shown}
            selection={selection}
            onToggle={onToggle}
            home={home}
            onExclude={onExclude}
            hideVerdict={shownVerdict !== null}
          />
          {loaded.moreCount > 0 && wanted === "" && (verdicts.length === 1 || shownVerdict === null) && (
            <p className="list-more">
              and {formatCount(loaded.moreCount, "smaller item")} · {formatBytes(loaded.moreBytes)}
            </p>
          )}
        </>
      )}
    </div>
  );
}
