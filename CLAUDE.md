# StorageJanitor — project guide for Claude Code

> Read this first. It is the full context for resuming work on this project in a
> fresh session: what it is, why it exists, how it's built, and how to develop,
> release, and deploy it. Pair it with the design doc at
> [`docs/plans/2026-06-02-storage-janitor-design.md`](docs/plans/2026-06-02-storage-janitor-design.md).

---

## 1. What this is

**StorageJanitor** is a native **macOS (Apple Silicon)** desktop app that scans the
**whole disk**, explains in plain English what is using space (including macOS's
opaque "System Data"), and removes only what the user chooses — deleting things
that rebuild themselves (caches, logs, build files) and moving everything else to
the Trash. Every removal is recorded in an audit log. In-app auto-updates.

- **Stack:** Tauri v2 (Rust backend) + React/TypeScript frontend (Vite).
- **Status:** v0.1.0 shipped (2026-06-04, the old developer-cache UI). Since
  2026-09-29 the product is being rebuilt as a general-user storage explainer —
  **product first, launch last** (see `docs/plans/2026-09-29-full-disk-explainer.md`).
- **Repo:** `github.com/IMPrimph/storage-janitor` (private since 2026-10-02; still never commit
  `dev-fixtures/`, `.impeccable/review/`, `reports/`, `research_notes/`; they hold
  personal paths or private data and are git-ignored).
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
6. **Scans are live** (the user rejected caching). One scan is held in memory for the session.
   Since 2026-10-01 the app also keeps the **sizes** from the last 12 scans (`scans.jsonl`) so it
   can show what grew; never file contents, and nothing is used in place of a fresh scan.

## 3. Architecture & layout

A Cargo workspace. The **core engine is a pure Rust crate with no Tauri
dependency**, so `cargo test -p storage-janitor-core` runs the safety-critical
logic in milliseconds without compiling the webview stack.

```
Cargo.toml                     workspace (members: src-tauri, crates/core)
crates/core/                   pure Rust engine (NO tauri dep) — the safety core
  src/fastwalk.rs              getattrlistbulk(2) reader (bytes on disk, file id, link count, mount points)
  src/tree.rs                  one-pass parallel scan → in-memory tree (hard links once, unreadable counted)
  src/volume.rs                whole-disk accounting: APFS volumes, free, purgeable, local snapshots
  src/locations.json           knowledge base: categories + known locations (description, verdict, why, owner apps)
  src/inventory.rs             sorts the tree into categories/items by longest-matching location
  src/findings.rs              things found by shape: build folders in code projects, Electron app caches, large old files
  src/apps.rs                  installed apps (Spotlight + Info.plist) and leftovers of deleted apps
  src/running.rs               running apps (lsappinfo) for the "app is open" guard
  src/clean.rs                 Cleaner: 5 guards; Delete (Safe only) or move to Trash (Safe/Review)
  src/access.rs                Full Disk Access detection
  src/audit.rs                 AuditLog: append-only JSONL, crash-safe
  src/license.rs               signed licence check, the paid-feature table, the free allowance
  src/fixes.rs                 local snapshot removal, Spotlight index measuring and rebuild (admin prompt)
  src/growth.rs                sizes of past scans, what grew
  src/lowdisk.rs               the low-disk warning's decision and launch agent
  src/memwatch.rs              memory watch: samples, warnings, history, what preceded a restart
  src/tier.rs                  Tier enum: Safe / Review / Protected
  examples/scan_bench.rs       timing + breakdown of a real scan
src-tauri/                     the Tauri app (Rust)
  src/views.rs                 what every screen shows, as pure functions over a scan Snapshot (+ tests)
  src/commands.rs              thin #[tauri::command] adapters + scan state
  examples/dev_fixtures.rs     dumps real view JSON to dev-fixtures/ for the UI harness
  tauri.conf.json              window/bundle/updater config (+ embedded pubkey)
src/                           React + TS frontend (Vite)
  App.tsx                      shell: sidebar (Free up space / What's using space / Apps / History), routing, selection
  screens/                     Home, Space (biggest items / what grew / categories / folders), Files, List, Apps, Memory, History, Settings, Onboarding, Scanning
  components/                  ItemList, Selection (bar + review sheet), Fixes, Unlock, StorageBar, Verdict
  devHarness.ts                DEV ONLY: fixture-backed commands for headless screenshots
index.html                     app webview entry (NOT the website)
website/                       the marketing landing page (deployed to Vercel)
PRODUCT.md, .impeccable/surfaces/  product truth + design brief (impeccable skill)
```

**Data flow:** `tree::scan` (Data volume) + `apps::installed_apps` → `Snapshot`
(inventory by knowledge base) → `views::*` → Tauri commands → React screens.
Removal: UI sends paths → `views::plan_removal` decides tier/disposal from the scan
(never from the UI) → `Cleaner` guards → audit log.

**Tauri commands:** `start_scan`, `cancel_scan`, `scan_progress`, `get_disk`,
`get_home`, `get_overview`, `get_category`, `get_tree`, `get_apps`, `get_history`,
`get_access`, `open_full_disk_access_settings`, `reveal_in_finder`, `get_app_icon`,
`quit_app`, `preview_removal`, `remove_items`, `get_fixes`, `run_fix`, `get_growth`,
`get_low_disk_warning`, `set_low_disk_warning`, `get_exclusions`, `set_excluded`, plus the four
licence commands in §4a. Heavy ones are `async fn`.

## 4. The safety model (the heart — do not weaken)

Verdicts come from the knowledge base (`locations.json`), **default-deny**:
- **Safe to delete** (`safe` → `Tier::Safe`) — rebuilds itself. May be deleted outright.
- **Check first** (`review` → `Tier::Review`) — the user might want it. Only ever
  moved to the **Trash**. Leftovers of deleted apps are always treated as this.
- **Keep** (`keep` → `Tier::Protected`) — never touched. Exception: an app's own
  data becomes Check first **only when that app is removed in the same batch**.
- Anything not found in the last scan → Protected.

`Cleaner` (`clean.rs`) enforces **five guards** before any removal:
1. **Tier gate** — Protected never; Review only to the Trash.
2. **Containment** — resolved path inside an allowed root (home, `/Applications`).
3. **Symlink-escape** — parent inside root but resolved target outside → reject.
4. **Root/owner** — refuses root-owned files (App Store apps → "use Finder").
5. **App running** — refuses while the owning app is open (UI offers "Quit <app>").

Trash moves use an exclusive rename (`renamex_np` + `RENAME_EXCL`): without Full
Disk Access the app can't see inside `~/.Trash`, so a name clash must fail, never
overwrite. Every removal is appended to
`~/Library/Application Support/StorageJanitor/history.jsonl`.

## 4a. Licensing (built 2026-10-01; no real payment provider yet)

$9.99 one-time. **No accounts, no user tracking, no telemetry**: the payment provider keeps the
customer list. Everything below works offline.

- `crates/core/src/license.rs` — a licence is `<payload>.<signature>` (Ed25519), verified against the
  public key embedded there. `Feature::needs_licence` is **the one table** of what is paid.
  `FREE_ALLOWANCE_BYTES` (2 GB) is what the free version may remove, counted from the removal history.
- Enforced in the backend, never in the UI: `commands::plan_batch` (shared by
  `preview_removal` and `remove_items`) charges each item with `views::over_allowance`; `views::home` withholds the items of locked suggestions.
- Commands: `get_licence`, `activate_licence`, `remove_licence`, `open_purchase_page`. The key is stored
  in `~/Library/Application Support/StorageJanitor/licence.key`; events go to `licence.jsonl` beside it.
- `commands::exchange_key` is where a provider's one activation call will go. Today the key the buyer
  pastes **is** the signed licence.
- **Provider: Polar (chosen 2026-10-02; merchant of record, pays an Indian individual, license keys built in).**
  Set up in the dashboard (`polar.sh/dashboard/storage-janitor`): product "StorageJanitor Full Version",
  $9.99 one-time, with a License Keys benefit (prefix `SJ`, 5 activations, buyers can deactivate).
  Organization ID `28cace23-3e65-4987-a220-1944bd376b62`; checkout link
  `https://buy.polar.sh/polar_cl_F0gqKVS9QfamSDakjfusfXLRcI9tK05N7wXwJ0AZxmQ`. Neither is a secret, and
  Polar's public `POST /v1/customer-portal/license-keys/activate` and `/validate` need **no API key**, only
  the organization ID and the buyer's key. **Activation goes through a small Cloudflare Worker (decided
  2026-11-01):** Polar's `SJ` keys can't pass `license::verify`, and the private key can't ship in the app, so
  the Worker holds it, checks the key with Polar and returns a signed licence. After that the app is offline.
  Not built yet; that waits on a Cloudflare account and on the owner's identity check and payout setup passing
  (if Stripe refuses an Indian individual, fall back to Paddle).
- **The embedded key is a DEVELOPMENT key** (private half: `~/.tauri/storage-janitor-licence-dev.key`,
  never commit). Before the first paid release: `licence_tool generate` a production key, replace
  `PUBLIC_KEY`, keep the private key safe. Mint a test licence with
  `cargo run -p storage-janitor-core --example licence_tool -- mint <key-file> <id> <date>`.
- UI harness: add `&licence=free` to a `?screen=` URL for the free version; `?screen=unlock` opens the sheet,
  `?screen=fix` a fix sheet, `?screen=grew` the What grew tab (fixes and growth are made-up data there).
- **The 2 GB limit is the gate, not the lists.** Locked suggestion lists withhold their items, but the
  same items can still be reached through "By category" and the Apps screen. That is accepted: a free
  user can see and understand everything, and still can't remove more than the allowance. Only
  removals made without a licence count (`AuditEntry.metered`); history from before the free version
  counts for nothing, and emptying something from the Trash is not charged twice.
- Paid today (`Feature`): opening suggestion lists, the system fixes, what grew, the low-disk warning.
  Free: scan, verdicts, the Trash and installer suggestions, measuring the
  Spotlight index, removing up to 2 GB (uninstalling apps counts toward that).
- App files under `~/Library/Application Support/StorageJanitor/`: `history.jsonl`, `licence.key`,
  `licence.jsonl`, `scans.jsonl`, `exclusions.json`, `low-disk-warned`. The low-disk agent is
  `~/Library/LaunchAgents/com.storagejanitor.lowdisk.plist` (only when the user turns the warning on).
- **Memory watch** (2026-11-01, free for now): a switch on the Memory screen and in Settings. It installs
  `~/Library/LaunchAgents/com.storagejanitor.memorywatch.plist`, which keeps the app's own executable running with
  `--watch-memory` (`commands::watch_memory`, `memwatch::run`). It samples every 5 s, warns through `osascript`, and
  keeps app names and sizes in `memory-history.jsonl` (+ `.1`, 64 MB at most) in the support folder. It never quits
  anything itself. The switch asks `launchctl print` whether the watcher is really running, not whether the file exists. Alert thresholds in `memwatch.rs` are provisional until recordings of real freezes exist.
  UI harness: `?screen=memory` with `&memory=low|critical`, `&watch=off|stopped`, `&history=empty` (made-up data).
- **The free allowance is counted twice** (2026-10-13): from the metered removals in `history.jsonl`, and from
  `license::AllowanceMark`, a plain number in `~/Library/Preferences/com.storagejanitor.app.allowance` that only
  goes up. The larger wins, so deleting the support folder or reinstalling no longer resets the 2 GB. It is a
  speed bump, not a lock: deleting both resets it, and nothing offline can stop that. The website says a note
  stays after uninstalling but does not print its path (owner may choose to print it). When the app is signed
  with a Developer ID, keep the mark in the Keychain too (unsigned, macOS would ask for the password after
  every update). The stronger, separate hole is key sharing: a licence works on any Mac until Polar's
  activation is wired.
- **Audience (owner, 2026-10-13): both, equally.** Non-technical Mac owners and developers. The homepage has a
  section for each, built from the rules (`ANY_MAC`, `DEVELOPER_MAC` in the generator).

## 5. Key technical decisions / gotchas (learn from these)

- **First run scans straight away.** Full Disk Access is asked for afterwards, from Home, with the
  real "N GB not checked yet" figure (decided 2026-10-02). Uninstalling ticks the app's data with it;
  "Also remove its data" can be unticked.
- **Removal order matters:** `commands::remove_batch` removes apps first and re-plans each remaining
  path against what really went, so an app's data never goes without its app. `plan_batch` is
  monotone (a stopped item stays stopped) and shared by the preview and the removal.
- **Headless Chrome on this Mac often doesn't exit** after `--screenshot`; use a script that kills it
  (or the DevTools-protocol capture) and wrap long runs in `caffeinate -i`.

- **Scanner = `getattrlistbulk(2)` + rayon** (`fastwalk.rs`). A naive walk does one
  `stat()` per file; on caches with 100k+ files that dominates. `getattrlistbulk`
  returns hundreds of entries *with sizes* per syscall. This is the macOS fast
  path (MacDirStat uses it). It is **unsafe FFI** — correctness is gated by the
  core tests, including a **parity test** (`tree.rs`) against an `lstat` walk.
  **Do not "optimize" it without keeping those tests green.** Sizes are **bytes on
  disk** (`ATTR_FILE_ALLOCSIZE`), hard links counted once. `ATTR_CMN_ERROR` comes
  right after the returned-attrs header (a past parse-order bug read out of bounds).
- **Scan the Data volume (`/System/Volumes/Data`), not `/`** — firmlinks would double-count.
  On APFS, per-volume "used" comes from `ATTR_VOL_SPACEUSED`, not `statfs` (container-wide).
- **Toolchain: Command Line Tools only, NO Xcode.** Rust stable (1.99 on 2026-10-10), Node 22. `cargo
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
cargo test -p storage-janitor-core      # core: scanner, guards, knowledge base, apps
cargo test -p tauri-app --lib           # views: removal decisions (slower: builds the app)
cargo clippy --workspace --all-targets
npm run build                           # tsc + vite (frontend typecheck)
npm run tauri dev                       # run the app (closing the window stops it)
```

**Checking UI without touching the user's machine** (never send keystrokes/clicks
to their desktop): `cargo run --release -p tauri-app --example dev_fixtures`, then
`npx vite --port 1420`, then headless Chrome on
`http://localhost:1420/?screen=home|space|apps|history|review|welcome|list:<id>`
(add `--force-dark-mode` or `--blink-settings=preferredColorScheme=1` for light).

Self-check before claiming done: the three test/lint commands above plus `npm run
build`. Match existing style (descriptive names — see global `~/.claude/CLAUDE.md`).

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

Static site in `website/`, deployed on Vercel at https://storage-janitor.vercel.app. The Vercel project's root directory is `website/`, so its config is
`website/vercel.json` (a config at the repo root is ignored): `framework: null`, empty build command, so Vercel
serves the folder as-is; it also redirects to trailing-slash addresses, caches `fonts/`, `img/` and the demo's assets,
and sets the security headers (a strict CSP, so test the demo after changing it).
**Pushing to `main` auto-redeploys.**

- **Pages** (15, rebuilt 2026-10-13 with a new look and for search; three guides added 2026-11-01): `/`, `/guides/` (the hub), `/pricing/`,
  `/about/`, `/what-it-touches/` (a plain summary, never the rules), five guides
  (`/what-is-system-data-on-mac/`, `/mac-storage-full/`, `/clear-cache-on-mac/`,
  `/time-machine-local-snapshots/`, `/free-up-space-mac-developers/`) and two comparisons
  (`/storagejanitor-vs-daisydisk/`, `/storagejanitor-vs-cleanmymac/`). Each reading page opens with a direct
  answer, then "In short", then the detail, then FAQs and "Read next". **The rules stay private (owner, 2026-11-01): no page, demo or `llms.txt` may list or quote `locations.json`.**
- **Generated, then committed:** `python3 scripts/build_website.py` writes every page, `404.html`,
  `sitemap.xml`, `robots.txt`, `llms.txt`, the IndexNow key file and `favicon.svg` (shared nav, footer and
  closing band; JSON-LD: Organization, WebSite, WebPage, SoftwareApplication, Article, FAQPage, HowTo,
  BreadcrumbList, ItemList). Edit copy in that script, not in the HTML; a new guide is one `article(...)` call
  plus a line in `GUIDES`, `PUBLISHED` and `LAST_MODIFIED`. Bump `LAST_MODIFIED` only for pages you edit.
  `style.css`, `site.js`, `img/`, `fonts/`, `og.png`, `favicon.ico` and `apple-touch-icon.png` are kept by hand.
- **Look** (`DESIGN.md`, "Website"): its own look, not the app's. Deep pine (`#0b3b2c`) opens and closes
  every page, mint (`#5ee6a8`) is the primary action, the middle is white with a pale green band, and
  headlines are Bricolage Grotesque (self-hosted in `fonts/`). No storage category is green, so green stays
  the product's colour. Light and dark follow the visitor's system setting.
- **Working demo (`/demo/`, in the home page's hero):** the real React app over `src/demoBackend.ts`, a made-up Mac
  in the visitor's browser that answers every command as `commands.rs` and `views.rs` do. It reads
  `scripts/demo-fixtures/rules.json`, only the rules its made-up Mac uses, because it ships to every visitor: **never
  import `locations.json` there.** Touches nothing and sends nothing; the desktop build leaves it out. `npm run build:demo` writes
  `website/demo/`, which is committed: **rebuild it after any UI change**, and add new commands to `demoBackend.ts`.
  Below 900 px wide the hero keeps its screenshot. It is `noindex` and not in the sitemap.
- **`site.js` is an extra, never a requirement:** the phone menu, the storage bar's switch, the example list's
  running totals, the rules search and the contents marker. Every page must read and work with it turned off.
- **Screenshots** (`img/*.webp`) are real app captures with **synthetic demo data**, taken through
  the dev harness; never publish captures of a real disk. To re-capture: move `dev-fixtures/` aside,
  copy `scripts/demo-fixtures/*.json` into a fresh `dev-fixtures/` (plus `home-free.json`, a copy of
  `home.json`), capture `?screen=home|space|review` at 1120×720 @2x (phone crops from a 584-wide
  window), convert with `cwebp`, then put the real fixtures back. `pane-*` and `sheet-*` are cut out of
  `space-*` and `review-*` (the content pane without the 512 px sidebar; the review sheet at x 501, y 49,
  1238×1342): re-cut them after a re-capture. Cutting is fine; never redraw a screenshot.
- **Claims:** price is $9.99 one-time. Every claim must be true of the app as built, and competitor
  claims must not go beyond the competitor's own pages (re-read 2026-10-01, dated and linked). Facts about
  macOS are stated in Apple's or the tool's own terms and linked (Apple Support, `man tmutil`).
  No testimonials, user counts, ratings or benchmarks exist; do not add any, in the copy or in the JSON-LD.
- **Search (SEO, and AI answers):** Google's own guidance (its generative-AI search guide, 2026-07) is that
  AI answers use the same index and ranking as Search, so there is no separate trick: indexable pages, helpful
  first-hand content, text that matches the page data, good page experience. What the site does for it: one
  h1 and ordered headings, a direct answer first, dated and sourced claims, canonical addresses, a sitemap with
  real change dates, page data on every page, `robots.txt` naming the search and AI crawlers that must be
  allowed to be quoted (OpenAI, Anthropic, Perplexity each document this), and `llms.txt` (Google ignores it;
  some other tools read it). **Don't** add pages that only reword another page for a different search phrase:
  Google treats that as spam. Google no longer shows FAQ results, and shows its app result only with a real
  rating, so the page data describes the app without earning those. Checks run on 2026-10-13: Lighthouse
  (SEO 100), a link, heading and page-data audit, Chrome and WebKit at ten widths.
- **After a deploy:** run `./scripts/indexnow.sh` (tells Bing and other IndexNow engines the pages changed;
  it refuses to run until the key file is live). Once, by the owner: add the site in Google Search Console and
  Bing Webmaster Tools and submit `sitemap.xml`. When the site moves to its own domain, change `BASE` in the
  generator and rebuild.
- **Coming soon (owner, 2026-11-01):** the site is live ahead of the app. Every Download button says "Coming
  soon" and isn't a link (`get_button` in the generator); the page data has no download or offers. Restore them
  at launch, in the order the launch list gives: release first, then the site.

## 10. Current state & possible next work

- ✅ v0.1.0 shipped (old UI), auto-update live, website live.
- 📋 **Launch to-do list** (2026-10-13): `docs/plans/2026-10-13-launch-todo.md`. Every open item, split
  into what only the owner can do, the decisions owed, and what Claude does next. The owner wants to
  come back to it at the end; tick items there as they are done.
- 🚧 Task-first rebuild in progress — status and task list in
  `docs/plans/2026-09-29-full-disk-explainer.md`. Launch work (notarization,
  pricing, licensing, marketing) is deliberately last; research in `reports/`.
