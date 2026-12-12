import { spawnSync } from "node:child_process";
import { createRequire } from "node:module";

const require = createRequire(import.meta.url);
const fromMac = process.platform === "darwin";
if (!fromMac && process.platform !== "win32") {
  throw new Error("Run the Windows build on macOS or Windows.");
}

const target = fromMac ? "x86_64-pc-windows-gnu" : "x86_64-pc-windows-msvc";
const env = { ...process.env };
if (fromMac) {
  // Recent macOS loaders require aligned LINKEDIT data in host proc macros.
  // Keep those build-time dylibs unstripped. The Windows executable stays optimized.
  env.CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_STRIP = "none";
  env.CARGO_PROFILE_RELEASE_BUILD_OVERRIDE_DEBUG = "1";
}
const cli = require.resolve("@tauri-apps/cli/tauri.js");
const result = spawnSync(process.execPath, [cli, "build", "--target", target, "--bundles", "nsis"], { env, stdio: "inherit" });
if (result.error) throw result.error;
process.exitCode = result.status ?? 1;
