---
version: 1
slug: "website-index-html"
primary_target: "website/index.html"
related_targets: ["website/style.css"]
---

# StorageJanitor website — surface brief

**Scope:** the marketing site in `website/` (static, no build step). **Mode:** Persuade for the homepage and
pricing; Read for the guides and comparison pages. Inherits the app's visual world (DESIGN.md).

## Job and audience
Two audiences, equally (owner, 2026-10-13): a non-technical Mac owner whose disk is full, and a developer whose
tools have filled it. Both usually arrive from a search or an AI answer about "System Data", "Mac storage full",
developer caches, or a CleanMyMac/DaisyDisk alternative. They must believe three things within one screen: it
shows what is using the space, it says what is safe to remove, and it costs $9.99 once.

## Proof on hand
Real app screens (demo data, no personal files), the verdict vocabulary, the review-before-remove sheet, the
price. No testimonials, user counts, awards or benchmarks against rivals exist — none are claimed.

## Constraints
Price $9.99 one-time (owner decision 2026-10-01). Name kept. Competitor facts only from the market report,
dated September 2026 and linked. Apple Silicon only, internal disk only, not yet notarized: all stated plainly.

## Direction contract
Rewritten 2026-10-13: the owner asked for the site to be completely revamped, look included, and to be built for search. The earlier contract ("the app's own sheet", graphite and cool grey, a condensed face) is retired.

THESIS: The product is still the pitch, but the site now has a look of its own. The first screen shows the real app answering "how much is safe to delete", standing on a deep pine ground, with the download beside it. It refuses the category's scare totals, mascot art and feature-icon grids.

OWN-WORLD: Pine opens and closes every page; mint is the one thing to press; the middle is white with a pale green band. Bricolage Grotesque for headlines and figures, system font for reading text. No storage category is green, so green is the product's colour: safe. Verdicts are a dot plus a word. The storage bar is drawn live in the app's category colours.

STORY: The visitor sees the app's answer, opens System Data up with a switch, ticks an example list to see what would be deleted and what would go to the Trash, sees the list that precedes every removal, compares it honestly with DaisyDisk and CleanMyMac, and downloads. Guides answer the searches that bring people in, quoting the app's own rules.

FIRST VIEWPORT: Pine bar (mark, wordmark, Guides, vs DaisyDisk, vs CleanMyMac, Pricing, mint Download). Left-aligned headline on two lines, "See what's filling your Mac. Free up what's safe.", the lead on the left and the download offer on the right, then the app window at full column width showing "12.4 GB safe to delete right now", half on the pine.

FORM: Product-first Mac utility page with two interactive proofs (the bar's switch, the tickable list). Code-led, no comp (no image generation). Signature moment: the grey System Data block opening into its named parts when first scrolled to.

FINISH: built and checked 2026-10-13 (Chrome and WebKit, ten widths, light and dark, script off, Lighthouse); DESIGN.md records it. `.impeccable/design.json` has not been refreshed and still describes the earlier site.
