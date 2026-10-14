# Full-disk explainer — working plan

**Goal:** explain every gigabyte on the Mac to a non-technical user — what it is, who owns it,
whether it's safe to remove and why — then clean safely. Product first; launch is the last step.

## Decisions (2026-09-29, owner delegated)
- **Scan the whole Data volume** (`/System/Volumes/Data`, skipping mount points), not just `~`.
  Other APFS volumes (System, Preboot, VM, Recovery) are sized from volume stats, not walked.
- **One scan → one in-memory tree for the session.** Every view reads the tree; no re-walks.
  Still a *live* scan each time the user scans (no persisted results yet).
- **Sizes = bytes on disk** (`ATTR_FILE_ALLOCSIZE`), hard links counted once. APFS clones: later.
- **Unreadable is a state, not zero.** Folders we can't list are counted and shown.
- Safety model (tiers + Cleaner guards + audit log) stays the only delete path.

## Data model
- `tree::Node { name, kind: Folder|File|SmallFiles, size, file_count, unreadable, children }`
  - files ≥ 1 MiB are their own leaf; smaller files roll into one `SmallFiles` node per folder.
- Later: knowledge layer maps a path → { owner app, category, plain-English description,
  verdict (safe / removable-with-consequence / keep), why }.

## Baseline (this Mac, M-series 12 cores, warm cache, Terminal without Full Disk Access)
| Scan | Time | Found |
|---|---|---|
| Data volume, old `dir_total` (logical) | 14.8 s | 225.7 GB |
| `~` only | 13.2 s | 181.5 GB |
| `du -sk` Data volume | 98.7 s | 212.4 GB |
| APFS "capacity consumed", Data volume | — | 308.1 GB |
Explore drill-in re-walked the subtree each click (up to ~13 s per click).

## Who we build for
A non-technical Mac owner (often 256 GB) whose Mac says "storage almost full" and shows a huge,
unexplained "System Data". They are anxious, distrust "cleaner" apps (CleanMyMac deleted real
data for people), and want: *what is using my space, can I delete it, and will I break anything?*
Developers (Xcode, Docker, npm…) were a secondary audience in this plan; since 2026-10-13 the owner's
decision is **both audiences, equally**.

## UX structure (to be refined + visually designed with impeccable before building)
**Form factor:** native-feeling macOS window — sidebar + content, default ~1040×720, min ~760×520,
follows system light/dark, system font for UI text, decimal GB (1 GB = 1000³, what Finder and
System Settings use).

**Flow:**
1. **Welcome (first run):** one-line promise ("See exactly what's using your Mac's storage — and
   what's safe to remove"), privacy line ("Nothing leaves your Mac. Nothing is removed without
   your OK."), primary button **Scan my Mac**.
2. **Full Disk Access step:** why it's needed in plain words, **Open System Settings** button,
   auto-detect the grant (probe `~/Library/Safari`/`Mail`), **Relaunch** if macOS needs it, and
   **Scan without it** (results then show a "couldn't look inside" block).
3. **Scanning:** progress as % of the disk's used space (we know it up front), files counted,
   area being read, **Cancel**. Results appear progressively. Target ≤ 15 s.
4. **Overview ("Your Mac"):** headline "412 GB of 460 GB used · 48 GB free"; one stacked bar with
   Apple-style categories (Apps, Documents, Photos & Media, iCloud Drive, Mail & Messages,
   iPhone backups, Developer, Caches, Leftovers from deleted apps, System Data, macOS, Couldn't
   read, Free); a **"You can safely free X GB"** card with the top 3 items; then category rows
   (icon, name, size, one-line description, chevron).
5. **Category / item detail:** items grouped by owning app (app icon + name), size, plain-English
   "what it is", verdict badge (**Safe to remove** / **Removable — you'll lose …** / **Keep**),
   expandable **Why?**, actions **Reveal in Finder** and **Remove** (only when allowed).
6. **All files (explorer):** breadcrumb, **List / Map** toggle (list default; treemap optional),
   every folder annotated with owner + meaning when known, "Unknown" said honestly.
7. **Review & remove:** checkboxes add items to a bottom bar "Review & remove · 3 items · 12 GB"
   → confirm sheet (items, total, Trash vs permanent, what regenerates) → progress → result
   ("Freed 11.8 GB · 1 skipped: Slack is running") → History.
8. **History:** timeline of removals with totals; export log.
9. **Settings (gear):** Trash vs permanent default, excluded folders, Full Disk Access status,
   updates.

**Global buttons:** Rescan (with "scanned 2 min ago"), Review & remove, Settings. Shortcut ⌘R rescan.

## Edge cases to handle
- No Full Disk Access → partial scan, explicit "X GB we couldn't look inside" + Grant button.
- Protected by macOS even with FDA (root-only, other users) → own labelled block, never hidden.
- Scan cancelled → partial results clearly labelled; rescan while scanning; no removing mid-scan.
- Item changed or gone between scan and removal → skip with a note, never fail the whole batch.
- Owning app is running → block removal ("Quit Slack first").
- Moved to Trash doesn't free space until emptied → say so; Trash shows as its own item.
- Local snapshots / purgeable → space returns later; explain instead of promising instantly.
- iCloud "Optimize storage" files take ~0 on disk → show as "in iCloud", not as used space.
- Our total vs System Settings differ → reconcile and explain the gap.
- Very low disk (< 5 GB free) → prominent warning, suggest permanent removal of safe items.
- Big disks (4–8 TB, 10M+ files) → memory and time stay acceptable; progress keeps moving.
- Small/resized windows → sidebar collapses, paths truncate in the middle with tooltip.
- Accessibility: full keyboard navigation, VoiceOver labels, contrast in both themes, reduced motion.
- Errors: scan failure, permission denied on remove, partial remove, updater failure.
- External drives: out of scope (internal disk only; decided 2026-10-02).

## UX v2 — task-first (2026-09-30, replaces the "rooms / stickers / pile" UI)
After a competitor teardown (CleanMyMac, DaisyDisk, Mole, BuhoCleaner, MacCleaner Pro, a real
"fix System Data" user video) the app is organised around jobs, not a storage taxonomy:
- **Free up space (home):** "X GB safe to delete right now" + one button (safe items pre-selected,
  review optional) + suggestions with verbs (allow access, large developer files, installers in
  Downloads, apps unused 6 months, leftovers of deleted apps, iPhone backups).
- **What's using space:** Apple-style bar with the System Data bracket; tabs **Biggest items**
  (default) / By category / Folders.
- **Apps:** size + data + last opened; select to move app and its data to the Trash (App Store /
  root-owned apps: pointed to Finder).
- **History.** Plain words: Safe to delete / Check first / Keep; checkboxes + a selection bar;
  "Quit <app>" offered when an app blocks removal.
- Backend: `src-tauri/src/views.rs` (pure view functions over a scan `Snapshot`), core `apps.rs`
  (installed apps via Spotlight, leftover detection), `running.rs` (5th guard), Trash disposal.
- UI verification: `cargo run --release -p tauri-app --example dev_fixtures` then Vite +
  headless Chrome with `?screen=home|space|apps|history|review|welcome|list:<id>` (dev only).

## Task list
Status: ✅ done · 🟠 partly done · 🟡 built, not yet verified in the running app · ⬜ todo

**A. Scanning engine (core)**
- ✅ A1 Tree scanner: one pass, bytes on disk, hard links once, unreadable counted, mount points
  skipped, progress counters, cancel (`tree.rs`, 7 tests). Whole Data volume: 12.0 s, 207 MB.
- ✅ A2 Fix `ATTR_CMN_ERROR` parse-order bug in `fastwalk.rs` (was an out-of-bounds read).
- ✅ A3 Tauri: `start_scan`, `scan_progress`, `get_tree` served from the tree (no re-walk).
- ✅ A4 Cancel command + progress as % of used space + current area being scanned + "found so far".
- 🟠 A5 Reuse the read buffer per thread (done, thread-local 128 KB); node shrunk (`Box<str>`, `Box<[Node]>`).
  Peak 121 MB on the real disk vs the < 100 MB target.
- ✅ A6 APFS clones: files sharing a clone id are counted once (`ATTR_CMNEXT_CLONEID` + `EF_MAY_SHARE_BLOCKS`).
  Per-file private size was dropped: +10 s scan time for 0.03 GB of accuracy.
- ✅ A7 (moot) Old aggregator/Cleanup removed; every view reads the scan snapshot.

**B. Whole-disk reconciliation**
- ✅ B1 Volume breakdown: Data / System (macOS) / Preboot / VM (swap) / Recovery & other from
  volume stats; container used and free.
- ✅ B2 Purgeable space and local snapshots (`tmutil listlocalsnapshots`).
- ✅ B3 "Couldn't read" and "unexplained" remainders, so the total always adds up.
- ✅ B4 Full Disk Access detection (macOS 27-safe probe).

**C. Knowledge layer (what is it, who owns it, can I remove it)**
- ✅ C1 Category model matching Apple's Storage categories + System Data sub-parts.
- ✅ C2 Installed-apps index: Spotlight + Info.plist fallback, icons via sips, last opened.
- ✅ C3 App data mapped to apps; unmatched bundle-id folders = leftovers (home only, shared runtimes excluded).
- ✅ C4 Knowledge base: path pattern → description, verdict, consequence, why — 88 locations in 16
  categories (messaging, browsers, iPhone backups, Mail, logs, installers, Xcode/simulators, Docker,
  AI model stores, Steam…).
- ✅ C5 Fix the Spotify rule (offline music lives in its cache).
- ✅ C6 Installers, unused apps, leftovers, large old files, build folders by shape (node_modules, Rust/Java
  target, venv, framework caches, .build, Pods, .terraform) and Electron app caches (`findings.rs`).

**D. UX / UI (designed with impeccable, verified in the running app)**
- ✅ D1 Shape pass: information architecture, screens, states and copy (impeccable).
- ✅ D2 Task-first visual direction, light + dark verified (headless screenshots).
- ✅ D3 App shell: sidebar navigation, toolbar (Rescan), Settings at the sidebar foot, window sizing.
- ✅ D4 Welcome + Full Disk Access onboarding.
- ✅ D5 Scanning screen with progress, current area, "found so far", stop-and-show.
- ✅ D6 Overview: headline, stacked bar, "safely free" card, category rows.
- ✅ D7 Category / item detail with verdicts, Why?, Reveal in Finder.
- ✅ D8 All files explorer: list + map, annotations, breadcrumb.
- 🟡 D9 Selection bar, review sheet (delete vs Trash, Quit app), done screen — verified in the harness, not yet a real removal in the app.
- 🟡 D10 History and Settings (always-Trash, access, updates, history file). History with real receipts not yet seen.
- ✅ D11 Empty, error (refresh failed), partial (stopped scan) and low-disk states; decimal GB formatting.
- ✅ D12 Accessibility + small-window pass (tab ARIA, focus trap, heading focus, 780 px): harness screenshots.

**E. Safe removal**
- ✅ E1 Check-first items only ever go to the Trash; "everything to Trash" option; exclusive rename.
- ✅ E2 Fifth guard (app running) + "Quit <app>" in the review sheet.
- ✅ E3 Remove items chosen anywhere in the app (not just per-rule), still through the Cleaner.
- 🟡 E4 Per-item results (done screen, History) + live removal progress (`removal-progress` event). Harness only.
- ✅ E5 Audit log write failures surfaced, not swallowed.

**Progress notes (2026-09-29)**
- C4 partly done: `crates/core/src/locations.json` has 16 categories and ~75 locations with
  description / verdict / why. Still missing: messaging apps, other browsers, Mail downloads
  detail, installers, creative-app caches, project `node_modules` / `target` detection.
- D9/E4: review sheet + removal wired to `preview_removal` / `remove_items` (Cleaner guards,
  tier decided server-side from the knowledge base). Not clicked through in the app yet.
- Removed as dead after the rewrite: `aggregator`, `classifier`, `rules` + `default-rules.json`,
  `scanner`, `fastwalk::dir_total`, `Cleaner::plan`, commands `get_groups/plan_app/clean_app/get_disk`.
- Verified in the running app (dark mode): welcome, access step, scanning, overview, room,
  all files, narrow window. Not yet checked: light mode, History with receipts, review sheet.

**G. After the Reddit reconciliation (2026-10-01; evidence in `research_notes/reddit-mac/RECONCILIATION.md`)**
Decisions: app removal is free; the free version removes up to 2 GB; scan sizes MAY be saved between
launches (for growth tracking only); fixes that need administrator rights ask with the standard macOS
password prompt at the moment of the fix.
- 🟠 G1 Sign and notarize: the secrets are listed (commented out) in `release.yml`; needs the owner's Apple Developer account.
- ✅ G2 Public rules page `/what-it-touches/`, generated from `locations.json` by `scripts/build_website.py`.
- ✅ G3 App removal free; the 2 GB allowance is the only meter on removal.
- ✅ G4 Site says free to scan and to remove up to 2 GB, $9.99 once for the full version.
- ✅ G5 Local snapshots: finding, explanation, one-click removal (no password needed; verified on a real snapshot by the ignored test in `fixes.rs`).
- 🟡 G6 Spotlight index: only an administrator can read it, so a free "Measure" row asks for the password and reads its size; over 10 GB the paid "Rebuild" row appears. Neither run for real.
- ✅ G7 Swap: "Restarting gives space back" when swap is over 2 GB. Purgeable was already on the home screen.
- 🟡 G8 "Big, and only you can make them smaller" suggestion (Keep items over 5 GB with advice); WhatsApp and Photos library rules added. Not seen with real data (needs Full Disk Access).
- ✅ G9 Target finder on the home screen.
- 🟡 G10 What grew: sizes of the last 12 scans kept in `scans.jsonl`; "What grew" tab. Seen in the harness with made-up growth; needs two real scans.
- 🟡 G11 Low-disk warning: hourly launch agent running `--check-disk`, switch in Settings. The check runs; installing the agent and the notification are not exercised.
- 🟠 G12 Claude Code and Codex session histories recognised (Check first). Cursor worktrees not added: no verified path.
- 🟠 G13 "Don't suggest this again" per item, list in Settings. Cloud-synced folders are skipped for big-file suggestions (section I); external drives are out of scope.
- 🟡 G14 Compiles for Intel; the release workflow builds a universal app. Not run on an Intel Mac.

**H. Five-agent review and fixes (2026-10-01/02)**
Reviewed: core safety, backend and paywall, frontend code, usability, website truth. 120 findings; fixed except those listed here.
- ✅ Core: build-folder and app-cache shapes tightened; JetBrains, Puppeteer, Terraform → Check first; Cleaner refuses the root itself and unresolvable paths, reports bytes on disk and partial deletes; leftovers match by vendor; growth keeps the first scan of the day.
- ✅ Backend: an app's data never goes without its app (apps removed first, plan is monotone, apps charged first); one removal at a time; the batch stops if History can't be written; Trash items aren't metered.
- ✅ UI: lists reload after removal; honest done screen; free button says what it frees; System Data line on Home; scan first, Full Disk Access asked afterwards; "Also remove its data" per app; one purchase label; US spelling.
- ✅ Website: false claims corrected, competitor facts re-read 2026-10-01, screenshots re-captured from `scripts/demo-fixtures/`.
- 🟠 Not done: search/sort/show-paths on lists; a strict CSP; hard-link attribution between scans; mount points inside Safe folders; expandable app rows; plain names in History.
- 🟡 Not exercised in the real app: removal and uninstall, Spotlight measure and rebuild, first run, low-disk agent.

**I. After the review (2026-10-02)**
- ✅ Cursor worktrees (`~/.cursor/worktrees`, Check first). Path confirmed from Cursor's docs; Cursor isn't installed on this Mac, so its bundle id in the rule is unverified (a wrong id only means the "app is open" guard doesn't fire for it).
- ✅ Cloud-synced folders in home (Dropbox, OneDrive, Google Drive, Box, MEGA, pCloud): big old files inside are never suggested. `~/Library/CloudStorage` and iCloud Drive were already Keep.
- ✅ Search field on lists longer than 8 items; "Copy path" in an opened row.
- ⛔ External drives: decided 2026-10-02 not to support them. The app scans the internal disk only (the website already says so).
- 🟠 Not built: sort by date; a strict CSP (wants a test pass in the real app).

**Launch to-dos (owner)**
- 🟠 Polar identity check: Aadhaar was refused ("unable to verify"); retry with a passport, live capture on the phone. Then the payout account. If Stripe refuses an Indian individual, fall back to Paddle.
- 🟠 Buy the domain; set it as the product URL in Polar and tell Claude so the site, sitemap and app links move to it.
- 🟠 Decide the refund policy and a support email; then the terms, privacy and refund pages can be written (Polar's review looks for them).
- 🟠 Apple Developer account for notarization.
- 🟠 After Polar approves: wire `exchange_key` to Polar's activate endpoint and point "Get the full version" at the checkout link (IDs are in `CLAUDE.md` §4a).

**F. Launch (last)** — notarization, licensing, pricing, website, marketing. See
`reports/Mac storage cleaner market analysis.md`.
