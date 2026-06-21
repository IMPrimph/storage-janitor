# StorageJanitor — project guide for Claude Code

> Read this first. It is the full context for resuming work on this project in a
> fresh session: what it is, why it exists, how it's built, and how to develop,
> release, and deploy it. Pair it with the design doc at
> [`docs/plans/2026-06-02-storage-janitor-design.md`](docs/plans/2026-06-02-storage-janitor-design.md).

---

## 1. What this is

**StorageJanitor** is a native **macOS (Apple Silicon)** desktop app that scans the
disk, groups usage by the app that owns it, and **safely reclaims regenerable
developer caches** (npm, Yarn, Puppeteer, uv, pip, Homebrew, Xcode DerivedData,
Docker, browser caches) — without ever deleting application *data*. It has a
visual disk breakdown, a treemap explorer, an audit log of every deletion, and
in-app auto-updates.

- **Stack:** Tauri v2 (Rust backend) + React/TypeScript frontend (Vite).
- **Status:** **v0.1.0 shipped** (2026-06-04). Released on GitHub, auto-update live.
- **Repo:** `github.com/IMPrimph/storage-janitor` (public). Remote uses SSH alias `git@github-personal:IMPrimph/storage-janitor.git`.
- **Website:** https://storage-janitor.vercel.app (deployed on Vercel).

## 2. Origin & thought process (why it exists)

It started as a hands-on session reclaiming **~66 GB** on the author's Mac. The
mysterious **"System Data" (127 GB)** in macOS Storage settings turned out to be a
*residual bucket* — everything macOS can't classify, mostly **`~/Library` caches +
APFS snapshots + orphaned data from deleted apps**. The real bloat was **developer
caches**: Yarn 45 GB, npm `_cacache` 21 GB, Docker 19 GB, Puppeteer/uv ~16 GB.

Key insight that shaped the product: **macOS itself classifies whole-disk usage
badly** (it's computed by subtraction). So rather than out-classify Apple on
everything, the app focuses on the **high-value, achievable core**: the
developer-cache cleanup story, presented safely. Prior art studied: DaisyDisk,
CleanMyMac ("Safety Database" allowlist), MacDirStat & Spacie (native `fts`/
`getattrlistbulk` scanners).

**Decisions locked in (in order, via brainstorming):**
1. Ambition: (a) personal tool → (b) shareable → maybe (c) product. Build the
   core so promoting to (b)/(c) is purely *additive* (distribution layer), never a rewrite.
2. **Stack:** originally Swift/SwiftUI, then **pivoted to Tauri (Rust + React)**
   because the user didn't want to install Xcode — Tauri builds with the Command
   Line Tools alone. (The 38-test Swift core was deleted and re-ported to Rust.)
3. **UI:** hybrid 4 tabs — Overview · Cleanup · Explore · History. Built in value
   order: Cleanup first, then Overview, Explore, History.
4. **Delete model:** immediate permanent delete (no undo) + a confirm-preview
   modal. The **audit log is the record of truth** (no undo to fall back on).
5. **Safety model:** 3-tier, default-deny classification + 4 deletion guards
   (see §4). "Delete cache, never data" is structural, not hoped-for.
6. **No caching of scan results** — every scan/drill is live, so numbers are
   always accurate (the user explicitly rejected caching).

## 3. Architecture & layout

A Cargo workspace. The **core engine is a pure Rust crate with no Tauri
dependency**, so `cargo test -p storage-janitor-core` runs the safety-critical
logic in milliseconds without compiling the ~400-crate webview stack.

```
Cargo.toml                     workspace (members: src-tauri, crates/core)
crates/core/                   pure Rust engine (NO tauri dep) — the safety core
  src/tier.rs                  Tier enum: Safe / Review / Protected
  src/rules.rs                 CacheRule + RuleStore (loads default-rules.json)
  src/default-rules.json       the "safety database" (embedded via include_str!)
  src/classifier.rs            path → Tier, default-deny, longest-match-wins
  src/clean.rs                 Cleaner: the 4 guards + plan (dry-run) + clean
  src/audit.rs                 AuditLog: append-only JSONL, crash-safe
  src/scanner.rs               FileScanner facade (scan_files/total_size/child_sizes)
  src/fastwalk.rs              getattrlistbulk(2) + rayon parallel walker (the fast scan)
  src/aggregator.rs            per-app cache-vs-data rollup → AppGroup
src-tauri/                     the Tauri app (Rust)
  src/commands.rs              #[tauri::command] adapters over core
  src/lib.rs                   builder + plugin + handler registration
  tauri.conf.json             window/bundle/updater config (+ embedded pubkey)
  capabilities/default.json    permissions (core/updater/process defaults)
src/                           React + TS frontend (Vite)
  App.tsx                      all 4 tabs, modal, update banner, treemap (squarify)
  App.css                      hand-written styles (dark + mint aesthetic)
index.html                     app webview entry (NOT the website)
website/                       the marketing landing page (deployed to Vercel)
.github/workflows/release.yml  CI: build+sign+draft-release on v* tag
scripts/release.sh             version bump across the 3 version files
vercel.json                    pins Vercel to serve website/ statically (no build)
docs/plans/                    the validated design doc
```

**Data flow:** `scanner/fastwalk → classifier (tiers) → aggregator (per-app
groups)` exposed via Tauri commands; React tabs render from that. Every deletion
routes through the one `Cleaner`, so the guarantees hold everywhere.

**Tauri commands** (`src-tauri/src/commands.rs`): `get_groups`, `plan_app`,
`clean_app`, `get_history`, `get_disk` (statvfs), `get_tree` (treemap). The heavy
ones are `async fn` so the scan/delete runs **off the main thread** (keeps the UI
responsive).

## 4. The safety model (the heart — do not weaken)

Three tiers, **default-deny**: nothing is `Safe` unless a curated rule says so.
- 🟢 **Safe** — on the allowlist of regenerable caches (the `safe` paths in
  `default-rules.json`). Only these get a Clean button.
- 🟡 **Review** — large/unknown, shown but never deletable.
- 🔴 **Protected** — Application Support, system, other users → never deletable.

`Cleaner` enforces **four independent guards** before any delete (`clean.rs`):
1. **Tier gate** — refuses anything not `Safe`.
2. **Containment** — the *resolved* path must stay inside an allowed root (home).
3. **Symlink-escape** — parent inside root but resolved target outside → reject.
4. **Root/owner** — refuses root/system-owned files.

Plus a **dry-run `plan()`** that returns only guard-cleared items + sizes (the
confirm-preview). Deletions are appended per-item to
`~/Library/Application Support/StorageJanitor/history.jsonl` (JSON Lines,
crash-safe). Classifier uses **longest-match-wins** so a safe cache nested inside
a protected parent (e.g. `~/.npm/_cacache` under `~/.npm`) classifies correctly.

## 5. Key technical decisions / gotchas (learn from these)

- **Scanner = `getattrlistbulk(2)` + rayon** (`fastwalk.rs`). A naive walk does one
  `stat()` per file; on caches with 100k+ files that dominates. `getattrlistbulk`
  returns hundreds of entries *with sizes* per syscall. This is the macOS fast
  path (MacDirStat uses it). It is **unsafe FFI** — correctness is gated by the
  core tests, including a **parity test** that compares its total to a plain
  `std::fs` walk. **Do not "optimize" it without keeping those tests green.** Sizes
  are logical (data-fork length = `stat`'s `st_size`), consistent across the app.
- **Toolchain: Command Line Tools only, NO Xcode.** Rust 1.94, Node 22. `cargo
  build`/`run`/`test` and `npm run tauri dev` all work. (`swift test` does NOT — a
  past Swift detour hit a missing dylib; Swift was fully removed.)
- **Tauri sync vs async commands:** sync commands run on the **main thread** and
  freeze the UI during heavy work. Heavy commands MUST be `async fn`.
- **Updater signing key is PASSWORDLESS.** The first release build failed with
  "Wrong password for that key" because the GitHub secret held a *space*. The
  workflow now **hardcodes `TAURI_SIGNING_PRIVATE_KEY_PASSWORD: ""`** — keep it that
  way unless you regenerate the key with a real password (then update the secret +
  the embedded pubkey in `tauri.conf.json`).
- **`create-tauri-app --force` wiped the project dir once.** Never `--force`
  scaffold over a populated directory.
- **rust-analyzer can show stale errors** (e.g. a removed `jwalk` import) after
  `Cargo.toml` changes — `cargo check` is the source of truth; restart the LSP.
- **Distribution: NOT App Store.** The app needs Full Disk Access, which conflicts
  with the App Sandbox the store requires. It is currently **unsigned** → Gatekeeper
  blocks first launch; users run `xattr -cr /Applications/StorageJanitor.app` (the
  website banner shows this). Add Apple notarization ($99/yr Developer ID + App
  Store Connect API key as CI secrets) before sharing widely.

## 6. Develop

```sh
# fast — pure-logic core tests (no webview build):
cargo test -p storage-janitor-core      # 20 tests

# lint + typecheck:
cargo clippy --workspace --all-targets
npm run build                           # tsc + vite (frontend typecheck)
cargo check -p tauri-app                # full app compile

# run the app (opens a window; needs a desktop session):
npm install
npm run tauri dev                       # closing the window stops `tauri dev` (normal)
```

Self-check before claiming done: run `cargo test -p storage-janitor-core`, `cargo
clippy --workspace --all-targets`, and `npm run build`. Match existing style
(descriptive variable names, no cryptic abbreviations — see global `~/.claude/CLAUDE.md`).

## 7. Build the installable app locally

```sh
npm run tauri build
# → src-tauri/target/release/bundle/dmg/StorageJanitor_<ver>_aarch64.dmg
# drag to /Applications, then first launch:
xattr -cr /Applications/StorageJanitor.app   # unsigned → clears quarantine
```

## 8. Release / push / publish (the whole flow)

Releases are built + signed by GitHub Actions (`.github/workflows/release.yml`,
`tauri-apps/tauri-action`) and the app **self-updates** from GitHub Releases via
`tauri-plugin-updater`.

**Cut a release:**
```sh
./scripts/release.sh 0.1.1        # bumps package.json, tauri.conf.json, Cargo.toml
git add -A && git commit -m "release: v0.1.1"
git tag v0.1.1
git push && git push --tags       # the v-tag triggers the Release workflow
```
Then: GitHub → **Releases** → open the **draft** the workflow created → **Publish**.
Publishing makes `releases/latest` resolve (website Download buttons) and updates
`latest.json` (installed apps auto-prompt on next launch). The first release MUST
be published for any of this to work.

**Secrets / keys (DO NOT COMMIT):**
- Updater **private key**: `~/.tauri/storage-janitor-updater.key` (passwordless,
  outside the repo, gitignored via `*.key`). Losing it = can't ship updates to
  installed copies — back it up privately.
- GitHub repo secret **`TAURI_SIGNING_PRIVATE_KEY`** = the contents of that file.
- The matching **public key** is embedded in `src-tauri/tauri.conf.json`
  (`plugins.updater.pubkey`) and the updater endpoint is
  `github.com/IMPrimph/storage-janitor/releases/latest/download/latest.json`.

**Commit conventions:** end commit messages with
`Co-Authored-By: Claude Opus 4.8 <noreply@anthropic.com>`. The user handles git in
general; commit/push only when asked. Branch off `main` for shared work, but this
solo project commits to `main` and releases by tag.

## 9. Website

Static landing page in `website/` (`index.html`, `style.css`, `favicon.svg`,
`og.png`, `apple-touch-icon.png`, `robots.txt`, `sitemap.xml`). **No build step.**

- **Deployed on Vercel** at https://storage-janitor.vercel.app. The root
  `vercel.json` pins `framework: null`, empty build command, `outputDirectory:
  website` so Vercel serves the static folder (NOT the app's Vite frontend, which
  is what the repo root would otherwise build). Pushing to `main` auto-redeploys.
- Aesthetic matches the app: dark `#0e0f12`, mint accent `#45e6ad`, Bricolage
  Grotesque (display) + JetBrains Mono (numbers).
- The **OG image (`website/og.png`, 1200×630)** was rendered with **headless
  Chrome** from a temporary HTML template (regen the same way if the design changes).
- Full SEO: canonical, Open Graph, Twitter card, JSON-LD `SoftwareApplication`,
  robots + sitemap — all use the absolute base `https://storage-janitor.vercel.app`.
- A first-launch banner shows the `xattr` command (click-to-copy).
- Per the user, **GitHub/source links were removed** from the site; only the
  **Download** CTAs remain (→ `releases/latest`).

## 10. Current state & possible next work

- ✅ v0.1.0 shipped, auto-update live, website live.
- Possible next: broaden `default-rules.json` (more cache rules); **Apple
  notarization** before wide release; Vercel Analytics; a custom domain;
  incremental scan via FSEvents; snapshot/purgeable management (`tmutil`).
