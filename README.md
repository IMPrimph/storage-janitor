# StorageJanitor

A native macOS (Apple Silicon) and Windows (x64) desktop app, built with **Tauri (Rust backend +
React/TS UI)**, that scans the whole disk, explains in plain English what is using
space (including macOS's opaque "System Data"), and removes only what the user
chooses — deleting things that rebuild themselves (caches, logs, build files) and
moving everything else to the Trash. Every removal is recorded in an audit log.

Design doc: [`docs/plans/2026-06-02-storage-janitor-design.md`](docs/plans/2026-06-02-storage-janitor-design.md)

## Status

Being rebuilt from a developer-cache cleaner into a whole-disk storage explainer
for any Mac user: one scan, plain-English explanations for everything big, and
safe removal (delete what rebuilds itself, Trash the rest). See
[`docs/plans/2026-09-29-full-disk-explainer.md`](docs/plans/2026-09-29-full-disk-explainer.md)
and `CLAUDE.md` §3–4 for the architecture and safety model.

## Windows x64 test build

The toolbar lists mounted fixed and removable drives by letter and free space. Choosing another drive clears the selection and scans that drive. Growth and exclusions follow the volume ID. Scans measure allocated bytes, count hard links once and skip junctions, offline files and cloud placeholders. Cleanup checks the mounted volume and file ownership again. History records original paths under %LOCALAPPDATA%\StorageJanitor. Low-space warnings cover connected local drives.

The scan recognizes browser and developer caches, project output, installers, crash reports, Apple device backups, large old files and game libraries. System cleanup opens Windows tools for Disk Cleanup, restore points, indexing and Storage Sense. Emptying the Recycle Bin applies to the selected drive.

Apps shows registered programs and Start menu packages. Sizes use the scan or an installer estimate. Windows launch records and running apps supply last-use estimates. Only known dates qualify for the six-month suggestion. Scan the profile drive to include matched data folders. Later complete scans can identify folders left by previously installed desktop apps.

Uninstall uses Windows Installer, WinGet or the current user's package manager. Review the app and optionally select remaining desktop data for recycling. An uninstaller may remove its own files or settings. If a product is managed by Windows, ambiguous or unsupported, open Installed apps from the Apps screen.

**Develop on a Mac.** For the Windows screens with synthetic data, run `npm ci` and `npm run dev:windows-ui`. For an x64 installer, install the cross-compiler once and build:

```sh
brew install mingw-w64 nsis
rustup target add x86_64-pc-windows-gnu
npm run build:windows
```

The installer is `target/x86_64-pc-windows-gnu/release/bundle/nsis/StorageJanitor_1.0.0_x64-setup.exe`. Send the **setup executable** to the tester. It includes the WebView2 loader and can install the runtime if needed.

**Develop on Windows.** Install Node 22, stable Rust with the x64 MSVC target, Visual Studio C++ Build Tools with the Windows SDK, and WebView2. Run `npm ci`, then `npm run tauri dev`. Use `cargo test --locked --workspace` for native tests and `npm run build:windows` for the installer. GitHub Actions builds and tests the same MSVC target and uploads the installer as a workflow artifact. [Tauri Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows)

**Windows updates.** Launch and Settings use the signed Tauri feed at /download/windows.json. To stage a release, run `npm run stage:windows -- <path-to-tested-setup.exe>` with the existing updater key available. This creates the versioned installer and manifest under website/download. Deploy both together through the website release process. The test build has no Authenticode signature.

**First PC test.** Install as your usual user, scan the drive and compare its capacity and free space with File Explorer. StorageJanitor uses decimal GB. For a reversible check, put a disposable file larger than 1 MiB in Downloads, scan again, select it under Downloads and check the Recycle Bin preview. Confirm, check History, then restore the file from the Recycle Bin. Test the optional watchers by enabling them in Settings, closing the app and reopening it.

## Running it on another Mac

There is no `.env` file and none is needed: the app has no server, no API keys and no accounts.

1. Install the Xcode Command Line Tools (`xcode-select --install`; full Xcode is not needed).
2. Install Rust stable with rustup, Node 22 and Python 3 (Python only builds the website).
3. Clone the repository (it is private: the owner adds you on GitHub), then run `npm install`.
4. Run `npm run tauri dev` to start the app, or the test commands below.

Every environment variable the code reads is optional: `SJ_LICENCE` (a licence for the
`dev_fixtures` example), `SHOW_UNREADABLE` (a `scan_bench` option) and `TAURI_DEV_HOST`.

Three jobs need a private key that is never in the repository and never shared in chat:

- **Testing the full version by hand** needs a licence. Ask the owner for a test licence string
  minted with the development key; never share the key file itself.
- **`npm run tauri build`** stops at the end without the updater key. Build without update files
  instead: `npx tauri build --bundles app --config '{"bundle":{"createUpdaterArtifacts":false}}'`.
- **Releases** are built by GitHub Actions with repository secrets (`TAURI_SIGNING_PRIVATE_KEY`, and
  the Apple ones once notarization is set up). Only the owner manages those.

Not in the repository on purpose (git-ignored): `dev-fixtures/`, `reports/`, `research_notes/` and
`.impeccable/review/` hold personal data. For the UI harness, use the demo data in
`scripts/demo-fixtures/` (see `CLAUDE.md` section 9).

## Develop

```sh
# fast — pure-logic tests, no webview compile:
cargo test -p storage-janitor-core

# typecheck + build the frontend:
npm install
npm run build

# compile the whole app (core + commands + tauri):
cargo check -p tauri-app

# run the app (opens a window; needs a desktop session):
npm run tauri dev
```

Why a separate `core` crate: it has no Tauri dependency, so `cargo test -p
storage-janitor-core` runs the safety-critical logic in milliseconds without
compiling the ~300-crate webview stack.

## Safety model

Every removal flows through `core::clean::Cleaner`: nothing is removed unless the
last scan's knowledge base allows it, anything the user might want goes to the
Trash (never deleted), and five independent guards refuse protected, out-of-bounds,
symlink-escaping, system-owned, or in-use items. Each removal is appended to
`~/Library/Application Support/StorageJanitor/history.jsonl`.

## Distribution & auto-updates

Releases are built and published by GitHub Actions (`.github/workflows/release.yml`)
using `tauri-action`. The app self-updates from GitHub Releases via
`tauri-plugin-updater`: on launch it reads `latest.json`, and if a newer signed
version exists it shows an in-app **"A new version is available"** banner →
Install & Restart.

**One-time setup (you do this, outside the repo):**

1. Create a **public** GitHub repo at `github.com/IMPrimph/storage-janitor`
   (if you use a different name/owner, change the `plugins.updater.endpoints`
   URL in `src-tauri/tauri.conf.json` to match).
2. Add two repository secrets (Settings → Secrets and variables → Actions):
   - `TAURI_SIGNING_PRIVATE_KEY` — the **contents** of `~/.tauri/storage-janitor-updater.key`
     (run `cat ~/.tauri/storage-janitor-updater.key` and paste). **Keep this safe and
     never commit it** — losing it means you can't ship updates to installed apps.
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` — leave empty (the key was generated
     without a password).
3. Push the code.

**Cutting a release (every update):**

```sh
./scripts/release.sh 0.1.0     # bumps version in package.json, tauri.conf.json, Cargo.toml
git add -A && git commit -m "release: v0.1.0"
git tag v0.1.0 && git push && git push --tags
```

The tag triggers the workflow → builds the Apple-Silicon `.dmg` + signed updater
artifacts → creates a **draft** GitHub Release. Review it, then click **Publish**.
Installed copies (and yours) pick up the update on next launch.

**Installing it yourself (first time / before any release):**

```sh
npm install && npm run tauri build
# → src-tauri/target/release/bundle/dmg/StorageJanitor_*.dmg  (drag to /Applications)
```

**macOS Gatekeeper (unsigned for now):** the app isn't Apple-notarized yet, so the
first open shows "unidentified developer." Either **right-click the app → Open →
Open**, or run `xattr -dr com.apple.quarantine /Applications/StorageJanitor.app`.
Before sharing widely, add notarization (Apple Developer account, $99/yr →
Developer ID cert + App Store Connect API key as CI secrets); the build pipeline
then signs + notarizes automatically.
