# StorageJanitor

A native macOS (Apple Silicon) storage analyzer and **safe** cache cleaner for
developers, built with **Tauri (Rust backend + React/TS UI)**. It groups disk
usage by the app that owns it and reclaims regenerable caches behind guards that
make deleting application *data* structurally impossible — with a full audit log
of every deletion.

Design doc: [`docs/plans/2026-06-02-storage-janitor-design.md`](docs/plans/2026-06-02-storage-janitor-design.md)

## Status

- **Core engine (Rust): ✅ complete, 18 passing tests.**
- **Tauri command layer + minimal React Cleanup/History UI: ✅ wired, compiles.**
- Built and verified with the **Command Line Tools only — no Xcode required.**

| Layer | Component | Tests |
|---|---|---|
| `core` | `classifier` — path → tier, default-deny, longest-match-wins | 6 |
| `core` | `rules` — embedded `default-rules.json` safety database | 1 |
| `core` | `clean` — 4 guards (tier · containment · symlink-escape · root-owned) + dry-run plan | 6 |
| `core` | `audit` — append-only JSONL, crash-safe | 2 |
| `core` | `scanner` — `walkdir`, no symlink follow | 2 |
| `core` | `aggregator` — per-app cache-vs-data rollup | 1 |
| app | `src-tauri/src/commands.rs` — `get_groups`/`plan_app`/`clean_app`/`get_history` | — |
| ui | `src/App.tsx` — Cleanup table + confirm-preview + History | — |

## Layout

```
Cargo.toml                 workspace (src-tauri + crates/core)
crates/core/               pure Rust engine, NO tauri dep → fast `cargo test`
  src/{classifier,rules,clean,audit,scanner,aggregator,tier}.rs
  src/default-rules.json   the safety database (embedded via include_str!)
src-tauri/                 the Tauri app (Rust)
  src/commands.rs          thin #[tauri::command] adapters over core
  src/lib.rs               builder + handler registration
src/                       React + TS frontend (App.tsx)
docs/plans/                design doc
```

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

Every deletion flows through `core::clean::Cleaner`, which refuses anything not on
the curated `safe` allowlist, anything resolving outside the allowed roots
(including via symlink), and anything root-owned — and `plan()` previews exact
paths + sizes before `clean()` deletes. "Delete cache, never data" is four
independent guards, not a hope. Each deletion is appended to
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

## Next

- **Full Disk Access:** the app needs it (System Settings → Privacy) to see all
  caches; without it the scan degrades.
- Remaining tabs from the design: **Overview** (disk donut) and **Explore**
  (treemap); broaden `default-rules.json`.
- **Before public release:** add Apple notarization to the release workflow.
