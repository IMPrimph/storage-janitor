# Product

<!-- impeccable:product-schema 1 -->

## Platform

web

(A Tauri v2 desktop app: React/TypeScript UI in the macOS system WebView over a Rust core.
macOS on Apple Silicon only — it should behave and feel like a native Mac app, not a website.)

## Users
Two audiences, weighted equally:
- **Non-technical Mac owners** — often on a 256–512 GB MacBook — whose Mac says storage is
  almost full and shows a huge, unexplained "System Data". They are anxious, have tried or heard
  of "cleaner" apps that deleted real data, and want to know what is using space, whether they
  can remove it, and whether removing it will break anything.
- **Developers and power users** whose disks fill with Xcode, simulators, Docker, package-manager
  caches, AI model stores and build folders. They want exact sizes and paths fast, and control.

## Product Purpose
Diagnose the whole Mac's storage and explain every gigabyte in plain language — what it is,
which app owns it, whether it is safe to remove and why — then remove only what the user
chooses, safely, with a record of everything removed. Success: the user understands where their
space went (including System Data) and frees space without losing anything they cared about.

## Positioning
Explanation and proven safety, not "cleaning". A default-deny safety model (Safe / Review /
Protected), five independent deletion guards, a dry-run preview of exactly what will be removed,
and an append-only audit log of every removal. It says "we don't know" or "we couldn't read
this" rather than hiding a number. Neighbors either show a map without guidance (DaisyDisk) or
clean aggressively behind vague "junk" totals (CleanMyMac), or live in Terminal (Mole).

## Operating Context
- Opened when the disk is nearly full or macOS warns about storage — often mid-task, stressed.
- A full scan of the Data volume takes ~12 s on the reference Mac (3.9M files); results are live.
  Between launches the app keeps only the sizes from past scans, to show what grew.
- Needs Full Disk Access to see Mail, Messages, Safari, some containers; works partially without it.
- Numbers are compared against Finder and System Settings ▸ General ▸ Storage.

## Capabilities and Constraints
- Rust core (`crates/core`): whole-disk tree scan (bytes on disk, hard links once, unreadable
  folders counted), rule-based classification, Cleaner with guards, audit log. UI never touches
  the filesystem directly; every removal goes through the Cleaner.
- Nothing leaves the Mac: no telemetry, no account, no network except update checks.
- Sizes are shown in decimal GB (1 GB = 1000³ bytes) to match Finder/System Settings.
- Internal disk only for now; external drives later.
- Price: $9.99, one-time purchase, no subscription (owner decision, 2026-10-01). Still undecided:
  licence terms (Macs per licence, trial, refunds), the checkout, and Trash vs permanent default per verdict.

## Brand Commitments
- Name: StorageJanitor (kept; owner decision, 2026-10-01).
- Voice: calm, plain, honest — a knowledgeable friend. Never "junk", "speed up your Mac", fake
  urgency, or inflated "found X GB of junk" numbers.

## Evidence on Hand
- Market research: `reports/Mac storage cleaner market analysis.md` (competitors, user
  complaints, what builds trust). Plan: `docs/plans/2026-09-29-full-disk-explainer.md`.
- No testimonials, users, press or benchmarks versus competitors exist yet — do not fabricate any.

## Product Principles
1. Explain before you offer to remove; every size has a "what is this" and a "why".
2. Never delete what we can't prove regenerates; when in doubt, show and let the user decide.
3. The totals always add up — unknown and unreadable space is shown, not hidden.
4. Serve both audiences from one surface: plain answers first, exact paths one click away.
5. Every removal is previewed, reversible where possible (Trash), and recorded.

## Accessibility & Inclusion
Full keyboard navigation, VoiceOver labels, sufficient contrast in light and dark, respects
Reduce Motion. Verdicts never rely on color alone.
