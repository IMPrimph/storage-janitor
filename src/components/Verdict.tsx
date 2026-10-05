import type { Verdict } from "../api";

export const VERDICT_LABEL: Record<Verdict, string> = {
  safe: "Safe to delete",
  review: "Check first",
  keep: "Keep",
};

/** A verdict as a small dot plus its word — never colour alone. */
export function VerdictChip({ verdict }: { verdict: Verdict }) {
  return (
    <span className={`verdict verdict-${verdict}`}>
      <span className="verdict-dot" aria-hidden="true" />
      {VERDICT_LABEL[verdict]}
    </span>
  );
}
