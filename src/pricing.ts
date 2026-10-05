import type { Licence } from "./api";
import { formatBytes } from "./format";

/** The full version's price, as shown everywhere in the app. */
export const FULL_PRICE = "$9.99";

/** The one label every purchase action carries. */
export const GET_FULL_VERSION = `Get the full version — ${FULL_PRICE}`;

/** "2 GB": the free allowance as a round figure. */
export function freeAllowance(licence: Licence): string {
  return formatBytes(licence.allowanceBytes).replace(".0 ", " ");
}

/** The one way the app says how much the free version may still remove. */
export function allowanceText(licence: Licence): string {
  return licence.allowanceLeft
    ? `${formatBytes(licence.allowanceLeft)} of your free ${freeAllowance(licence)} left.`
    : `You've used your free ${freeAllowance(licence)}.`;
}
