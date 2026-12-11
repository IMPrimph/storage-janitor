import { windowsPC, drivePath } from "./platform";

// Decimal units (1 GB = 1000³ bytes) — the same numbers Finder and System Settings show.
const UNITS = ["bytes", "KB", "MB", "GB", "TB"];

export function formatBytes(bytes: number): string {
  if (bytes < 1000) return bytes <= 0 ? "Zero KB" : `${bytes} bytes`;
  const exponent = Math.min(Math.floor(Math.log10(bytes) / 3), UNITS.length - 1);
  const value = bytes / 1000 ** exponent;
  const decimals = value >= 100 || exponent <= 1 ? 0 : 1;
  return `${value.toFixed(decimals)} ${UNITS[exponent]}`;
}

export function formatCount(count: number, singular: string, plural = `${singular}s`): string {
  return `${count.toLocaleString()} ${count === 1 ? singular : plural}`;
}

export function formatRelative(date: Date, now: Date = new Date()): string {
  const seconds = Math.round((now.getTime() - date.getTime()) / 1000);
  if (seconds < 45) return "just now";
  const minutes = Math.round(seconds / 60);
  if (minutes < 60) return `${minutes} min ago`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours} h ago`;
  return date.toLocaleDateString(undefined, { month: "short", day: "numeric" });
}

export function formatDateTime(iso: string): string {
  const date = new Date(iso);
  if (Number.isNaN(date.getTime())) return iso;
  return date.toLocaleString(undefined, {
    month: "short",
    day: "numeric",
    hour: "2-digit",
    minute: "2-digit",
  });
}

/** Width of the bar under a size: its share of the largest size in the same list. */
export function barWidth(bytes: number, largest: number): string {
  return `${Math.max(largest > 0 ? bytes / largest : 0, 0.02) * 100}%`;
}

/** "/Users/you/Library/Caches" → "~/Library/Caches" for display. */
export function displayPath(path: string, home: string): string {
  if (windowsPC) return drivePath(path);
  return home && path.startsWith(home) ? `~${path.slice(home.length)}` : path;
}


/**
 * What to call an item: the knowledge-base title when the item is that exact
 * location ("pnpm store", with what it is beneath), otherwise its own name
 * ("Slack" inside "App caches"). The backend already names a folder that belongs
 * to an installed app after the app.
 */
export function itemTitle(
  item: { path: string; name: string; explanation: { path: string; title: string; description: string } },
  home: string,
): { primary: string; secondary: string } {
  const locationPath = item.explanation.path.replace(/^~/, home);
  if (item.path === locationPath) return { primary: item.explanation.title, secondary: item.explanation.description };
  return { primary: item.name.replace(/\.app$/, ""), secondary: item.explanation.title };
}

/** Freed space in human terms: "room for about 1,200 photos". */
export function roomFor(bytes: number): string {
  const photos = Math.round(bytes / 3_500_000);
  if (photos < 20) return "";
  if (bytes >= 8e9) return `room for about ${Math.round(bytes / 4e9)} HD movies`;
  return `room for about ${photos.toLocaleString()} photos`;
}
