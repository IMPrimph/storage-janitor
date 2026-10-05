---
version: 1
slug: "src-app-tsx"
primary_target: "src/App.tsx"
related_targets: ["src/App.css"]
---

# StorageJanitor desktop app — surface brief

**Scope:** the whole desktop app UI (`src/`). **Mode:** Operate.
**History:** the first direction ("Clear-out Inventory": rooms, stickers, a pile) was rejected by the
owner as not understandable. After a competitor teardown (CleanMyMac, DaisyDisk, Mole, BuhoCleaner,
MacCleaner Pro, a real "fix System Data" user video) the app was rebuilt task-first (2026-09-30).

## Job and audience
A Mac owner whose disk is filling up — a non-technical user on a 256–512 GB Mac or a developer with
repos, caches and toolchains. They arrive with one job: free space, and understand what the big
things are and whether removing them breaks anything.

## Outcome and proof
Success: one screen answers "how much can I safely free right now" with one button; a second shows
the biggest things on the Mac, each explained in plain English with a verdict. Proof is real data
from the scan: sizes that add up to the disk, items named after their app or project.

## Scope and boundaries
- Screens: Welcome, Full Disk Access, Scanning (live "found so far"), Free up space (home), What's
  using space (bar + Biggest items / By category / Folders), List (a suggestion or category), Apps,
  History, Settings, Review sheet (delete vs Trash, Quit app, progress, done).
- Anti-goals: invented metaphors or vocabulary, dashboards of equal-weight widgets, "junk"/"speed up"
  copy, fake urgency, glowing accents, deleting anything the user might want without the Trash.

## Direction contract
THESIS: One job per screen, one obvious action, plain words. The home screen is a single number
("7.6 GB safe to delete right now") with a single button, then a short list of suggestions that each
carry one size and one verb. It refuses both the category's dashboard of equal-weight tiles and the
"X GB of junk" scare total.

OWN-WORLD: A quiet macOS-native sheet — system font for UI, a condensed heavy face (Sofia Sans Extra
Condensed) only for big figures and headings, tabular numbers everywhere. Near-white/graphite
grounds, hairline-ruled lists, one green reserved for "safe" (the headline figure and verdict), amber
for "check first", flat category colour chips from the storage bar. Verdicts are a dot plus a word.

STORY: The user scans, sees how much is safe to free and frees it in one click (reviewing only if
they want), then works down suggestions (build folders, large files, unused apps, leftovers) and, if
curious, opens What's using space to read what each big thing is.

FIRST VIEWPORT: Sidebar left (Free up space · What's using space · Apps · History; Settings and
access status at the foot). Content: a thin disk line (free of total) at the top, the safe figure
large in green with "safe to delete right now", one sentence, primary "Free up X" and secondary
"See what's included"; below, a note when some space couldn't be read ("X not checked yet" + Allow
access — never offered as space to free), then "More you could free" suggestions as full-width rows
with a size and "Review". Primary action: Free up X.

FORM: Task-first Mac utility. Concept roll skipped on purpose: the rolled direction (Clear-out
Inventory) was rejected by the owner, and this form was derived from a competitor teardown instead;
code-led, no comp (no image generation available). Signature interaction: the one-click free — safe
items pre-selected, a review sheet that names each item in plain words and separates "Will be deleted
· rebuilds itself" from "Will move to the Trash", offers "Quit <app>" when an app is open, shows
removal progress, and ends on a done screen with the freed size in human terms.

FINISH: unreviewed and undocumented is unfinished; this build ends with the finish review, the verdict, DESIGN.md, and every shipping raster carrying its provenance
