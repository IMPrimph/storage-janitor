# StorageJanitor — macOS Storage Analyzer & Safe Cache Cleaner

**Design document** · 2026-06-02 · status: validated; implementation in progress (Tauri/Rust)

> A native macOS app for Apple Silicon that scans the whole disk, groups usage
> by the app that owns it, and lets a developer safely reclaim regenerable
> caches — with a structural guarantee that application *data* is never touched,
> and a full audit log of every deletion.

> **Stack pivot (2026-06-02):** originally designed for Swift + SwiftUI; switched
> to **Tauri (Rust backend + React/TS UI)** so the project builds with the Command
> Line Tools alone (no Xcode) and the UI can be written in the user's web stack.
> The architecture below is unchanged — only the implementation language moved.

---

## 1. Background & motivation

Grew out of a hands-on session reclaiming ~66 GB on the author's Mac. The
mystery "System Data" figure (127 GB) was almost entirely `~/Library` caches plus
orphaned data from deleted apps. The real bloat was **developer caches** — Yarn
(45 GB), npm `_cacache` (21 GB), Puppeteer Chromium (8 GB), uv (8 GB), Docker
(19 GB), plus app caches (Spotify 5 GB, Chrome). None of it personal data; all of
it regenerates.

Key insight: **macOS itself classifies whole-disk usage badly** ("System Data" is
a leftover computed by subtraction). So the app focuses on the high-value,
achievable core — the developer-cache cleanup story — presented safely.

## 2. Goals & scope

**Ambition path:** (a) personal tool first → (b) shareable/notarized later →
maybe (c) product. The MVP must be promotable by *adding* a distribution layer,
never a rewrite.

**Platform:** Apple Silicon only.

**Non-goals (YAGNI):** not classifying 100% of the disk; no FSEvents incremental
cache in MVP; no Mac App Store build (sandbox forbids Full Disk Access, see §9);
no undo (deletes are permanent — the audit log is the record).

## 3. Decisions log

| Decision | Choice | Why |
|---|---|---|
| Ambition | a → b → maybe c | Build core, bolt on distribution later |
| Tech stack | **Tauri (Rust backend + React/TS UI)** | Builds with CLT (no Xcode); UI in the user's web stack; Rust core is fast + safe. (Originally Swift/SwiftUI.) |
| Primary UI | **Hybrid: 4 tabs** (Overview · Cleanup · Explore · History) | Full vision; built in value order |
| Delete mechanism | **Immediate permanent delete** (default) | Personal tool; instant reclaim. Confirm-preview is the compensating control |
| Safety model | **3-tier, default-deny** (🟢 Safe / 🟡 Review / 🔴 Protected) | "Delete cache, never data" as a structural guarantee |
| Audit | **Append-only JSONL + History tab** | No undo, so the log is the record of truth |

## 4. Architecture (layers)

The UI never touches the filesystem directly. Everything funnels through a
UI-free **Rust `core` crate**, so all safety guarantees live in one testable place.

```
┌──────────────────────────────────────────────┐
│  UI layer (React + TS, in WKWebView)           │
│  4 tabs: Overview · Cleanup · Explore · History│
├──────────────────────────────────────────────┤
│  Tauri bridge (#[tauri::command])              │
│  scan · groups · plan · clean · history        │
├──────────────────────────────────────────────┤
│  core crate (pure Rust, no tauri dep)          │
│   • scanner    (walkdir, no symlink follow)    │
│   • classifier (allowlist → Safe/Review/Prot.) │
│   • aggregator (roll up → per-app groups)      │
│   • cleaner    (4 guards → plan → clean)        │
│   • audit      (append-only JSONL)             │
│   • rules      (the safety database, embedded) │
├──────────────────────────────────────────────┤
│  OS layer: std::fs / nix / TCC (Full Disk Acc.)│
└──────────────────────────────────────────────┘
```

**Key properties:**
- `core` is a pure Rust crate with **no Tauri dependency** → `cargo test -p core`
  runs fast without compiling the webview stack; reusable for a future CLI.
- **Rules are data** — an embedded `default-rules.json` of path patterns per app.
  New safe cache = new data. This is the "Safety Database".
- Tauri commands are thin adapters over `core`; React tabs render their output.

## 5. Scanner

- **Traversal:** the `walkdir` crate (Rust's fast, idiomatic recursive walker),
  symlinks **not followed** (`follow_links(false)`) so a link can't inflate or
  escape the walk. (Rust equivalent of the BSD `fts` approach from the original
  Swift design.)
- **Scope (bounded):** walk `~` + a short list of known system cache roots — not
  all of `/System` or `/`.
- **APFS-awareness:** track logical vs physical size; surface purgeable/snapshot
  space via `diskutil`/`tmutil`. (Clone/hardlink dedupe is a later refinement.)
- **Permissions:** needs **Full Disk Access**; without it the scan degrades
  gracefully and the UI shows a banner to grant it.

## 6. Safety rules + deletion core

Built **default-deny**: nothing is 🟢 unless a rule's `safe` pattern matches.

Rule shape (embedded JSON): `{ id, displayName, safe[], protected[], regenerates, note }`.
The classifier matches a path with **longest-match-wins** (a safe cache nested in
a protected parent → safe; unknown → review; tie → protected).

**Cleaner — four hard guards before any delete:**
1. **Tier gate** — refuses any path not 🟢.
2. **Containment** — the *resolved* (symlink-free) path must stay inside an allowed root.
3. **Symlink-escape** — parent inside a root but resolved target outside → reject.
4. **Root/owner** — refuses root/system-owned files.

Plus a **dry-run `plan`** that returns only guard-cleared items + sizes (the
confirm-preview), and `clean` that deletes and reports bytes actually freed,
collecting per-item failures rather than aborting.

## 7. UI + data flow

`scanner → file list → classifier (tiers) → aggregator → per-app groups`, exposed
via Tauri commands; React tabs render from that.
- **Overview** — disk donut + "N GB reclaimable".
- **Cleanup (built first)** — app rows (DATA 🔴 / CACHE 🟢) + Clean / Clean-all →
  confirm-preview → delete → live update.
- **Explore (last)** — treemap over the file list.
- **History** — renders the audit JSONL.

Every delete (button or treemap) routes through the same `cleaner`, so guarantees hold everywhere.

## 8. Audit log / History

Append-only **JSON Lines** at `~/Library/Application Support/StorageJanitor/history.jsonl`.
One record per item, written as it deletes (crash-safe; a torn trailing line is
skipped on read). Fields: `operationID, timestamp, trigger, app, path, bytesFreed,
status, regenerates`. History tab is reverse-chronological with Reveal/Export;
each row notes whether the cache regenerates (the realistic substitute for undo).

## 9. Permissions, distribution

- **TCC / Full Disk Access:** first launch → degraded scan → banner → grant → rescan.
- **Distribution (b/c):** Developer ID signing + notarization + `.dmg`. **No App
  Store** (sandbox forbids the FDA this app needs), same model as DaisyDisk.
  Tauri apps sign/notarize via the `codesign`/`notarytool` CLIs in the Command
  Line Tools — no Xcode required.

## 10. Testing

`core` is pure logic → `cargo test` against fixture temp directories:
classifier tiers; each of the four deletion guards rejects its bad case (symlink
escape, root-owned, untiered, out-of-bounds); audit records every item; aggregator
rolls up with nested-cache subtraction. Real temp dirs, no filesystem mocking.

## 11. Build order (milestones)

1. **M1 — `core` crate (Rust, TDD).** scanner · classifier · rules · cleaner (4
   guards) · audit · aggregator. *Fully testable headless via `cargo test`.*
2. **M2 — Tauri bridge + Cleanup tab.** Commands over `core`; React Cleanup UI.
3. **M3 — Overview + History tabs.**
4. **M4 — Explore (treemap).**
5. **(later) — Distribution:** sign + notarize + `.dmg`; broaden the Rules DB.

## 12. References (prior art studied)

- **MacDirStat**, **Spacie** — Swift + BSD `fts` scanners; reference for the scan
  + treemap approach and APFS correctness (now reimplemented in Rust/`walkdir`).
- **DaisyDisk** — Developer-ID + notarized, non-App-Store distribution model.
- **CleanMyMac** — "Safety Database" curated-allowlist approach to safe deletion.
- **Tauri v2** — Rust + system WebView app framework (chosen stack).

## 13. Open questions / future (v2+)

- FSEvents incremental scan + persistent cache.
- Snapshot/purgeable management (`tmutil thinlocalsnapshots`) in-app.
- Duplicate finder (size → partial hash → SHA-256).
- Scheduled scans + menu-bar reclaimable indicator.
- User-editable / community Rules (path to a credible product).

## 14. Incident note (2026-06-02)

During the Swift→Tauri pivot, scaffolding with `create-tauri-app --force` wiped
the populated project directory, deleting this doc (recreated from conversation)
and a project-local `.claude/` folder (contents not recoverable). Lesson: scaffold
into an empty subdir and merge; never `--force` over real files.
