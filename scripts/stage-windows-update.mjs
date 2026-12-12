// Stage the tested installer for the website's Windows-only Tauri update feed.
import { execFileSync } from "node:child_process";
import { createRequire } from "node:module";
import { copyFileSync, mkdirSync, readFileSync, renameSync, writeFileSync } from "node:fs";
import { basename, join, resolve } from "node:path";
import { homedir } from "node:os";

const require = createRequire(import.meta.url);
const config = require("../src-tauri/tauri.conf.json");
const windows = require("../src-tauri/tauri.windows.conf.json");
const name = "StorageJanitor_" + config.version + "_x64-setup.exe";
const installer = process.argv[2];
if (!installer || basename(installer) !== name) {
  throw new Error("Pass the path to the tested " + name);
}

const outDir = resolve("website/download");
const target = join(outDir, name);
const env = { ...process.env };
if (!env.TAURI_SIGNING_PRIVATE_KEY && !env.TAURI_SIGNING_PRIVATE_KEY_PATH) {
  env.TAURI_SIGNING_PRIVATE_KEY_PATH = join(homedir(), ".tauri", "storage-janitor-updater.key");
}
env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ??= "";
execFileSync(process.execPath, [
  require.resolve("@tauri-apps/cli/tauri.js"), "signer", "sign", resolve(installer),
], { env, stdio: ["ignore", "ignore", "inherit"] });

const signature = readFileSync(installer + ".sig", "utf8").trim();
function keyId(value) {
  const line = Buffer.from(value, "base64").toString("utf8").split(/\r?\n/)[1];
  const bytes = Buffer.from(line, "base64");
  if (bytes.length < 10) throw new Error("Invalid signing metadata");
  return bytes.subarray(2, 10);
}
if (!keyId(signature).equals(keyId(config.plugins.updater.pubkey))) {
  throw new Error("The signing key does not match this app's updater key.");
}
const endpoint = new URL(windows.plugins.updater.endpoints[0]);
const manifest = {
  version: config.version,
  notes: "StorageJanitor for Windows " + config.version,
  pub_date: new Date().toISOString(),
  platforms: { "windows-x86_64": { url: new URL(name, endpoint).href, signature } },
};
mkdirSync(outDir, { recursive: true });
copyFileSync(installer, target + ".tmp");
renameSync(target + ".tmp", target);
const feed = join(outDir, basename(endpoint.pathname));
writeFileSync(feed + ".tmp", JSON.stringify(manifest, null, 2) + "\n");
renameSync(feed + ".tmp", feed);
console.log("Staged", target, "and", feed);
