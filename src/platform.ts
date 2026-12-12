// The public demo always represents its sample Mac, including in Windows browsers.
export const windowsPC = import.meta.env.MODE !== "demo" && (
  /Windows/i.test(navigator.userAgent) ||
  (import.meta.env.DEV && new URLSearchParams(location.search).get("platform") === "windows")
);
export const device = windowsPC ? "PC" : "Mac";
export const systemName = windowsPC ? "Windows" : "macOS";
export const binName = windowsPC ? "Recycle Bin" : "Trash";
export const fileManager = windowsPC ? "File Explorer" : "Finder";

// The scan uses slash-separated paths relative to one volume. Get its actual drive from the backend.
let drive = "";
export function setSystemDrive(label: string | undefined) {
  if (label && /^[A-Z]:[\\/]?$/i.test(label)) drive = label.slice(0, 2);
}
export function drivePath(path: string) {
  if (path.startsWith("app:package:")) return "Microsoft Store app";
  if (path.startsWith("app:")) return "Windows desktop app";
  if (!path.startsWith("/")) return path;
  return drive + path.replace(/\//g, "\\");
}
