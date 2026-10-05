# StorageJanitor

A native macOS (Apple Silicon) storage analyzer and **safe** cache cleaner for
developers, built with **Tauri (Rust backend + React/TS UI)**. It groups disk
usage by the app that owns it and reclaims regenerable caches behind guards that
make deleting application *data* structurally impossible — with a full audit log
of every deletion.

Design doc: [`docs/plans/2026-06-02-storage-janitor-design.md`](docs/plans/2026-06-02-storage-janitor-design.md)

## Status

Being rebuilt from a developer-cache cleaner into a whole-disk storage explainer
for any Mac user: one scan, plain-English explanations for everything big, and
safe removal (delete what rebuilds itself, Trash the rest). See
[`docs/plans/2026-09-29-full-disk-explainer.md`](docs/plans/2026-09-29-full-disk-explainer.md)
and `CLAUDE.md` §3–4 for the architecture and safety model.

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
