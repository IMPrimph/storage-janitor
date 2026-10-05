---
name: StorageJanitor
description: A quiet, task-first macOS utility that says how much space is safe to free and frees it in one click.
colors:
  ground: "#f4f4f6"
  sidebar: "#ececf0"
  sheet: "#ffffff"
  ink: "#16181d"
  ink-2: "#555761"
  ink-3: "#6f717b"
  rule: "#e6e6eb"
  rule-strong: "#cfcfd6"
  hover: "#f2f2f5"
  press: "#e9e9ee"
  focus: "#3e63dd"
  primary: "#16181d"
  primary-ink: "#ffffff"
  danger: "#ce2c31"
  danger-ink: "#ffffff"
  safe: "#218358"
  review: "#d97706"
  review-ink: "#92400e"
  keep: "#8b8d98"
  hatch: "#d9d8de"
  category-applications: "#3E63DD"
  category-documents: "#978365"
  category-downloads: "#EF5F00"
  category-photos: "#CF3897"
  category-music: "#8E4EC6"
  category-icloud: "#0D74CE"
  category-mail-messages: "#0D7D72"
  category-ios-backups: "#5B5BD6"
  category-developer: "#107D98"
  category-trash: "#AD7F58"
  category-home-other: "#C9A988"
  category-other-users: "#A18072"
  category-app-data: "#5B5A63"
  category-caches: "#77757F"
  category-logs: "#9C9AA4"
  category-system-files: "#46454D"
  category-macos: "#26252B"
  category-not-visible: "#B8B6C0"
  category-fallback: "#8B8D98"
  site-ground: "#ffffff"
  site-band: "#f4f4f6"
  mark-tile: "#16181d"
  mark-tile-dark: "#2c2d33"
  mark-safe: "#3dd68c"
  window-close: "#ff5f57"
  window-minimize: "#febc2e"
  window-zoom: "#28c840"
typography:
  display:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "84px"
    fontWeight: 800
    lineHeight: 0.9
    fontFeature: "tnum"
  headline:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "54px"
    fontWeight: 800
    lineHeight: 0.95
    fontFeature: "tnum"
  title:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "36px"
    fontWeight: 800
    lineHeight: 1
  sheet-title:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "32px"
    fontWeight: 800
  section:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "22px"
    fontWeight: 800
    letterSpacing: "0.01em"
  figure:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "24px"
    fontWeight: 800
    fontFeature: "tnum"
  bar-label:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "18px"
    fontWeight: 800
    lineHeight: 1
    letterSpacing: "0.02em"
  body:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.45
  body-strong:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "15px"
    fontWeight: 650
  control:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "13px"
    fontWeight: 600
  label:
    fontFamily: "-apple-system, BlinkMacSystemFont, SF Pro Text, system-ui, sans-serif"
    fontSize: "12px"
    fontWeight: 600
    fontFeature: "tnum"
  path:
    fontFamily: "ui-monospace, SF Mono, Menlo, monospace"
    fontSize: "12px"
    fontWeight: 400
  site-hero:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "clamp(52px, 8.4vw, 96px)"
    fontWeight: 800
    lineHeight: 0.92
  site-heading:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "clamp(38px, 5.2vw, 60px)"
    fontWeight: 800
    lineHeight: 0.98
  article-title:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "clamp(42px, 6.4vw, 72px)"
    fontWeight: 800
    lineHeight: 0.98
  article-heading:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "clamp(30px, 4vw, 40px)"
    fontWeight: 800
    lineHeight: 1.02
  price-figure:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "clamp(72px, 11vw, 96px)"
    fontWeight: 800
    lineHeight: 0.85
    fontFeature: "tnum"
  ledger-size:
    fontFamily: "Sofia Sans Extra Condensed, Arial Narrow, sans-serif"
    fontSize: "26px"
    fontWeight: 800
    fontFeature: "tnum"
  site-body:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, system-ui, sans-serif"
    fontSize: "17px"
    fontWeight: 400
    lineHeight: 1.55
  article-lead:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 400
    lineHeight: 1.5
  site-control:
    fontFamily: "-apple-system, BlinkMacSystemFont, Segoe UI, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 600
rounded:
  bar: "4px"
  control-sm: "7px"
  control: "8px"
  panel: "10px"
  row: "12px"
  window: "14px"
  sheet: "16px"
  pill: "999px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "20px"
  page: "28px"
  site-section: "104px"
  site-section-compact: "68px"
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 13px"
    height: "30px"
  button-primary-large:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    rounded: "{rounded.panel}"
    padding: "0 22px"
    height: "44px"
  button-quiet:
    backgroundColor: "{colors.sheet}"
    textColor: "{colors.ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 13px"
    height: "30px"
  button-quiet-hover:
    backgroundColor: "{colors.hover}"
  button-danger:
    backgroundColor: "{colors.danger}"
    textColor: "{colors.danger-ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control}"
    padding: "0 13px"
    height: "30px"
  nav-item:
    textColor: "{colors.ink}"
    typography: "{typography.control}"
    rounded: "{rounded.control-sm}"
    padding: "0 9px"
    height: "30px"
  filter-chip:
    textColor: "{colors.ink}"
    rounded: "{rounded.pill}"
    padding: "0 12px"
    height: "28px"
  filter-chip-active:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
  suggestion-row:
    backgroundColor: "{colors.sheet}"
    rounded: "{rounded.row}"
    padding: "14px 16px"
  suggestion-row-hover:
    backgroundColor: "{colors.hover}"
  item-row:
    padding: "8px 12px 8px 2px"
    height: "56px"
  review-sheet:
    backgroundColor: "{colors.sheet}"
    rounded: "{rounded.sheet}"
    padding: "24px"
    width: "620px"
  notice:
    rounded: "{rounded.panel}"
    padding: "12px 14px"
  site-nav:
    backgroundColor: "{colors.site-ground}"
    height: "60px"
  site-button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "{colors.primary-ink}"
    typography: "{typography.site-control}"
    rounded: "{rounded.panel}"
    padding: "0 22px"
    height: "48px"
  site-button-quiet:
    textColor: "{colors.ink}"
    typography: "{typography.site-control}"
    rounded: "{rounded.panel}"
    padding: "0 22px"
    height: "48px"
  site-button-quiet-hover:
    backgroundColor: "{colors.hover}"
  site-button-small:
    rounded: "{rounded.control}"
    padding: "0 14px"
    height: "36px"
  app-window:
    backgroundColor: "{colors.sheet}"
    rounded: "{rounded.window}"
  ledger-row:
    padding: "16px 0"
  callout:
    rounded: "{rounded.row}"
    padding: "18px 20px"
  callout-note:
    backgroundColor: "{colors.site-band}"
  pitch:
    backgroundColor: "{colors.site-band}"
    rounded: "{rounded.sheet}"
    padding: "36px"
---

<!-- Recorded 2026-09-30 from the shipped build (src/App.css, src/rooms.ts, src/main.tsx, src/components, src/screens) and the current review captures. Code-led: no comp, no shipped rasters. Finish review round 1: fix; all 8 material fixes applied and recaptured; disposition: fix applied → ship. Frontmatter values are the light theme; dark values live in .impeccable/design.json and in the prefers-color-scheme block of src/App.css. -->

<!-- Extended 2026-10-01 to cover the marketing website, recorded from the shipped build (website/style.css, website/index.html, website/pricing, the four article pages, website/favicon.svg, generated by scripts/build_website.py) and the captures in .impeccable/review/site. An extension of this system, not a new world. Website finish review returned "fix" twice: 6 of 8 material fixes resolved in round one; the phone screenshots and the phone nav order were addressed in round two. One finding is open by design and belongs to the owner: the site states $9.99 while the download link still points at the old free release, so the site must not be deployed until a paid build exists. Site tokens are prefixed site- where they differ from the app; dark values live in .impeccable/design.json and in website/style.css. -->

# Design System: StorageJanitor

## Overview

**Creative North Star: "The Quiet Mac Sheet"**

StorageJanitor looks like a well-made native macOS window: a graphite or near-white ground, a slightly darker sidebar, one white (or charcoal) sheet for content, and hairline rules doing the structural work. The voice is plain and the layout is sparse. Each screen does one job and has one obvious action. The only loud element is a figure. Big numbers are set in a heavy extra-condensed face, and on the home screen that figure is green because it is the amount that is safe to delete.

Colour carries meaning, not decoration. Green means safe, amber means check first, red means danger, and nothing else uses those hues. Storage categories get flat, saturated label colours so the storage bar reads at a glance. The categories macOS folds into "System Data" share one slate family, so they read as a group. Verdicts always pair a dot with a word.

The system rejects the category's dashboard of equal-weight tiles, glowing accents and scare totals. Depth is tonal and ruled rather than shadowed. Only floating layers cast shadows: the review sheet and the selection bar.

The marketing website is the same sheet turned outward. It uses the app's tokens, a white ground with a cool-grey band for alternating sections, and the same condensed face at a larger marketing scale. The product is the pitch: real app screens sit inside a drawn Mac window, the verdict list reads like the app's own rows, and the price sits beside the download button. Pages are ruled, not carded.

**Key Characteristics:**
- macOS system font for all UI; Sofia Sans Extra Condensed only for figures, headings and bar labels.
- Tabular numbers on every size and count.
- Hairline-ruled, full-width lists instead of cards.
- Semantic colours used for one meaning each: safe, check first, danger.
- Flat category colour blocks, chips and legend squares shared by the bar, the category rows and the sidebar.
- Full light and dark themes that follow the system appearance.
- On the website: white and cool-grey bands, real app captures in a drawn window frame, ruled lists and tables, no eyebrow labels, icon-card grids or testimonials.

## Colors

The palette is neutral graphite with three semantic hues and a separate set of flat category colours.

### Primary
- **Graphite Ink** (primary / ink): the primary button fill, the active filter chip, the scan meter and body text. In dark mode it flips to near-white, so the primary action stays the highest-contrast object on the screen.

### Secondary
- **Safe Green** (safe): the home screen's headline figure, the "Safe to delete" verdict (dot and word), History totals, the done icon, the removal progress fill and the "access granted" state. Nothing else is green.
- **Check-first Amber** (review; text uses review-ink): verdict dots for "Check first", the "not checked yet" notice, the Quit-app row in the review sheet, the "access off" pill and item warnings. The dot colour is too light for body text, so amber text always uses review-ink.
- **Danger Red** (danger): the destructive "Remove N items" button and the low-disk state (meter fill and notice tint). Nothing else is red.

### Tertiary
- **Focus Indigo** (focus): the focus ring, text selection, the checked-row tint (7%), the update banner tint and the "share" magnitude bar. It is the only accent that carries no verdict meaning.

### Category label colours
Flat fills for storage categories (`src/rooms.ts`), each with a set text ink (white, except home-other, logs and not-visible, which use dark ink). Examples: developer is teal (category-developer), trash is clay (category-trash) and documents is khaki (category-documents). The System Data family (app data, caches, logs, system files, macOS) steps through one slate ramp. "Not visible" space uses a diagonal hatch in the hatch colour. Free space is a dashed outline with no fill.

### Neutral
- **Ground** (ground): the window background behind the sidebar and onboarding.
- **Sidebar** (sidebar): the source-list column.
- **Sheet** (sheet): the content pane, the review sheet and quiet buttons.
- **Ink 2 / Ink 3** (ink-2, ink-3): secondary text and tertiary meta or captions.
- **Rule / Rule Strong** (rule, rule-strong): hairlines between rows, and outlines drawn as inset rings.
- **Hover / Press** (hover, press): row and control state fills.
- **Keep Grey** (keep): the hollow ring for the "Keep" verdict.
- **Site Ground / Site Band** (site-ground, site-band): the website's page background and its alternating section background. The band is the app's ground colour; article headers, the pitch block, the note callout and inline code sit on it. In dark mode they become the app's dark ground and dark sidebar.

### Brand mark and window frame
- **Mark** (mark-tile, mark-tile-dark, mark-safe): a graphite rounded tile holding a storage bar of three blocks: white, keep grey and green. The green is the bright dark-theme safe value, fixed in the asset so it reads on graphite. On dark grounds the tile lifts to mark-tile-dark so it stays visible.
- **Window lights** (window-close, window-minimize, window-zoom): the three drawn traffic lights on the website's app window frame. They are the only place these hues appear and they carry no verdict meaning.

### Named Rules
**The Three Meanings Rule.** Green, amber and red each have exactly one meaning: safe, check first and danger. Category colours never use these hues. Developer, trash and documents were moved to teal, clay and khaki to keep that true.

**The One Green Figure Rule.** A screen shows at most one large green figure, and it is always the amount that is safe to free.

**The Real Caution Rule.** On the website, green appears only where something is safe (the hero's word "safe" and the "Safe to delete" verdict), and amber only on a real caution (the "Check first" verdict and the caution callout). Feature and included-list dots are ink-3, never green.

## Typography

**Display Font:** Sofia Sans Extra Condensed 700/800 (with Arial Narrow)
**Body Font:** macOS system UI (-apple-system, SF Pro Text, system-ui)
**Label/Mono Font:** ui-monospace / SF Mono, used only for file paths

**Character:** The native system face keeps the app feeling like a Mac utility. The heavy extra-condensed face gives the numbers a hand-set, labelled weight without adding decoration.

### Hierarchy
- **Display** (800, 84px, 0.9): the home screen's safe-to-delete figure. Its unit is set in the same face at 30px/700.
- **Headline** (800, 54px, 0.95): the "What's using space" used figure, and the onboarding and scanning titles (balanced wrap). The done title is 52px.
- **Title** (800, 36px, 1): page h1s (Apps, History, Settings, List). A trailing count is set in the system face at 16px/600 in ink-2.
- **Sheet title** (800, 32px): the review sheet's question, led by the amount ("Free up 6.1 GB?"), with the item count beneath.
- **Section** (800, 22px, 0.01em): in-page h2s such as "More you could free", with an optional system-face total aligned right.
- **Figure** (800, 24px, tabular): suggestion sizes, the sheet's "Frees now" total and History totals.
- **Bar label** (800, 18px, uppercase, 0.02em): names inside storage-bar blocks and treemap cells (17px). This is the only uppercase in the UI apart from the wordmark.
- **Body** (400, 14px, 1.45): descriptions capped at 58–70ch. Row names are 14.5px/600; suggestion titles are 15px/650.
- **Control** (600, 13px): buttons, nav items, tabs (13.5px) and back links.
- **Label** (600, 12px, tabular): verdict words, sizes in the nav and legend, bar sizes and toolbar meta.
- **Path** (mono, 12px, selectable): file paths under plain names, 11.5px in review lines.

### Website scale
The website uses the same two faces at reading-page sizes. Condensed headings are 800 with balanced wrap and no letter-spacing.
- **Site hero** (800, clamp(52px, 8.4vw, 96px), 0.92): the homepage h1, set on two lines. Its one green word is "safe".
- **Site heading** (800, clamp(38px, 5.2vw, 60px), 0.98): section h2s.
- **Article title** (800, clamp(42px, 6.4vw, 72px), 0.98): the h1 on guide, comparison and pricing pages, capped at 900px wide.
- **Article heading** (800, clamp(30px, 4vw, 40px), 1.02): h2s inside articles and the pitch block. Article h3s are system face, 19px/650.
- **Price figure** (800, clamp(72px, 11vw, 96px), 0.85, tabular): the price, with "once" beside it at 0.32em/700 in ink-2.
- **Ledger size** (800, 26px, tabular): sizes in the verdict ledger (24px under 860px). Table column heads are 24px; stacked row heads on phones are 22px.
- **Site body** (400, 17px, 1.55): reading text, 16px at 480px and below, capped at 68ch. Section leads are 18px and the hero lead is clamp(17px, 2vw, 20px), both in ink-2.
- **Article lead** (400, 20px, 1.5): the direct answer under an article title, in ink.
- **Site control** (600, 16px): buttons; the small nav button is 14px and nav links are 15px/500.
- **Meta** (13.5–14.5px, ink-3 or ink-2): captions, sources, breadcrumbs, updated dates and the terms line under the buttons.

### Named Rules
**The Condensed Only For Figures Rule.** The condensed face is for figures, h1/h2 headings and bar labels. Sentences, controls and lists use the system font. On the website it also sets the wordmark, comparison-table column heads and ledger sizes.

**The Tabular Numbers Rule.** Every size, count and progress figure uses `font-variant-numeric: tabular-nums`, so columns of sizes align.

## Layout

The app shell is a two-column grid: a 256px sidebar and the content column. At 960px and below the sidebar collapses to a 64px icon rail. Labels and counts hide, and the access pill becomes a 30px icon button with a title. The content column is a 52px toolbar (a non-heading section title, scan meta and "Scan again") above a scrolling sheet padded 28px 28px 40px. The toolbar title is blank on Apps, History and Settings because those screens carry their own h1.

Content has a max width that suits each screen: Home 880px, History 820px, Settings 760px, List/Apps 1000px, and Space/Files 1100px. The content pane is an inline-size container. Below 620px, item rows drop the verdict column and app rows drop the app/data split.

Spacing follows a loose 4px rhythm. Row gaps are 8–16px, section breaks are 20–28px and the page inset is 28px. List rows are at least 56px tall (apps 60px, files 50px). The home screen stacks vertically: the disk line (text plus an 8px meter over a rule), then the hero figure with its lead and actions, the "not checked yet" notice, and finally full-width suggestion rows.

**The One Job Per Screen Rule.** Each screen leads with one figure or title and offers one primary action. Secondary actions are quiet buttons. Nothing is laid out as a grid of equal-weight tiles.

### Website
A single centred column, `min(100% - 40px, 1120px)`, with reading text held to 68ch and wider article elements (tables, the ledger, the pitch) to 900px. Sections are padded 104px top and bottom (68px at 860px and below) and alternate between the white ground and the band, each band edged with 1px rules. The hero is centred: headline, one sentence (620px), a primary and a quiet button, the terms line, then the app window at up to 1000px, inside the hero with rounded corners and a one-line caption ("From a demo scan, not a real Mac. Shown: the full version."). Feature sections use a 6fr/5fr grid (heading and lead beside a short list of points, each point marked by a 1px rule on its left) with the screenshot spanning both columns beneath; the grid becomes one column at 860px.

Three breakpoints. At 860px and below the nav stops being sticky and its links move to their own scrollable row, and ledger rows restack. At 700px and below the window frame drops its lights, screenshots swap to tighter phone crops, the storage screenshot is replaced by the natively drawn storage bar, and tables stack into labelled blocks. At 480px and below body text is 16px and hero buttons go full width.

## Elevation & Depth

The system is flat and uses tonal layers: ground, then sidebar, then sheet. Hairline rules and inset 1px rings stand in for borders. Real shadows appear only on layers that float above the content.

### Shadow Vocabulary
- **Sheet shadow** (`box-shadow: 0 1px 2px rgb(22 24 29 / 6%), 0 8px 24px rgb(22 24 29 / 8%)`; dark: `0 1px 2px rgb(0 0 0 / 40%), 0 12px 32px rgb(0 0 0 / 45%)`): the review sheet, together with an inset 1px rule ring, over a 40% scrim.
- **Bar shadow up** (`box-shadow: 0 -1px 0 var(--rule), 0 -8px 24px rgb(22 24 29 / 6%)`): the selection bar that rises from the bottom of the content column.
- **Segment lift** (`box-shadow: 0 1px 2px rgb(0 0 0 / 12%)`): the active segment in a segmented control.
- **Window shadow** (`box-shadow: 0 0 0 1px var(--rule-strong), 0 1px 2px rgb(22 24 29 / 6%), 0 18px 48px rgb(22 24 29 / 14%)`; dark: `0 1px 2px rgb(0 0 0 / 40%), 0 18px 48px rgb(0 0 0 / 50%)`): the app window frame on the website, a hairline ring plus one soft shadow. Nothing else on the site casts a shadow.

### Named Rules
**The Inset Ring Rule.** Outlines are drawn as `inset 0 0 0 1px` rings in rule-strong, not with CSS borders. Drop shadows are reserved for the sheet and the selection bar, and on the website for the app window frame.

## Shapes

Corners are softly rounded and scale with the size of the object: 4px for bar blocks, 7px for nav items, icon buttons and category chips, 8px for buttons and segmented controls, 10px for notices and large buttons, 12px for suggestion rows and History receipts, and 16px for the review sheet. Pills (999px) are used for filter chips, the access badge and every meter. Verdict dots are 9px circles; category dots and legend squares are 8–10px with 2–3px corners. Dashed lines are native to the world: free space in the storage bar is a dashed outline, and History receipt lines use dashed rules. The one pattern fill is the 45° hatch for space the scan could not see.

The website keeps the same steps: 8px for the small nav button, 10px for buttons, 12px for callouts, 16px for the pitch block, and 14px for the app window frame (square at the bottom where the hero crops it). The mark is a rounded tile (15 of 64 units) holding three 4-unit-radius blocks. Chevrons on FAQ rows and guide links are drawn from two 2px borders, not glyphs or icons.

## Components

### Buttons
Compact and native: 30px high, 13px/600 text, 8px radius, and a 1px press-down on active.
- **Shape:** gently rounded (8px); the large variant is 44px high with a 10px radius and 15px text.
- **Primary:** a graphite fill with white text (inverted in dark mode). On hover the fill mixes 14% toward the ground.
- **Quiet:** a sheet fill with a 1px rule-strong inset ring; hover fills with the hover colour.
- **Danger:** a red fill, used only for the final remove action in the review sheet.
- **Icon button:** 28px square, 7px radius, in ink-2, turning to ink on a hover fill.
- **Focus:** a 2px focus-colour outline at 2px offset on every control.

### Chips
- **Filter chip:** a 28px pill with a rule-strong ring, 12.5px/600 text and a count at 70% opacity. When active it fills with the primary colour.
- **Segmented control:** a 2px-padded track at 7% ink, with 26px segments. The active segment is the sheet colour with the segment-lift shadow.

### Cards / Containers
- **Suggestion row:** a full-width 12px-radius row with a rule-strong ring and 14px 16px padding. It lays out a title with a detail line, a 24px condensed size, and "Review ›" in ink-2.
- **Notice:** 10px radius, a 10% amber tint over the sheet and a 30% amber ring, with an amber icon and one bold lead phrase. The low-disk variant uses a red tint. The access note reads "X not checked yet" and is never offered as space to free.
- **Receipt (History):** a 12px ring container with dashed internal rules.

### Inputs / Fields
- **Checkbox:** a 16px checkbox drawn as an outline when unticked and filled with primary when ticked. A checked row is tinted 7% focus. When a list has nothing selectable, the checkbox column collapses entirely and the list header offers only "Select all".

### Navigation
- **Sidebar:** a source-list style. Items are 30px high with a 7px radius, 13px/500 text, an ink-2 icon and a right-aligned tabular count in ink-3. Hover is a 6% ink wash; active is an 11% wash at weight 600. Settings and the access pill sit at the foot above a rule. The access pill is safe-green when access is on and an amber-tinted pill when it is off.
- **Tabs:** 13.5px/600 ink-2 labels. The active tab turns ink and gets a 2px ink underline sitting on the rule.
- **Breadcrumbs:** 13px/600 crumbs with hover fills. The current crumb is ink.

### Verdict
**The Dot Plus Word Rule.** A verdict is a 9px dot followed by its word ("Safe to delete", "Check first" or "Keep"). It is never shown by colour alone. For Safe, both the dot and the word are green. Check first has an amber dot and an ink-2 word. Keep is a hollow grey ring.

### Storage Bar (signature)
A 68px row of flat category blocks with 2px gaps and 4px corners. A block wide enough carries an uppercase condensed name and its size. Narrower blocks rely on the legend of 10px squares beneath the bar. A bracket above the bar spans "What macOS calls System Data". Hovering a block lifts it 2px and brightens it by 8%.

### Item Row
A hairline-ruled row at least 56px tall. The grid is name/meta, verdict, a 92px size cell and a chevron. The size cell stacks a tabular size over a 3px magnitude bar, scaled to the largest item in that list. Expanding a row turns the chevron 180° and reveals the description, "why", facts and actions, indented 42px.

### Review Sheet
A modal 620px wide with a 16px radius and 24px padding. It rises in over 200ms (`cubic-bezier(0.16, 1, 0.3, 1)`). Lines are grouped under "Will be deleted · rebuilds itself when needed", "Will move to the Trash" and "Will be skipped". Each line shows a plain name (e.g. "Claude · App cache") with its mono path beneath and a size on the right. The sheet also carries an amber Quit-app row when an app is open, a Trash-instead checkbox, a condensed "Frees now" total, and Cancel beside a danger button. During removal it shows a green progress meter, then ends on a done state with a 52px condensed freed figure.

### Website Navigation
A 60px bar on a 92% ground with a background blur and a 1px rule beneath: the mark and condensed wordmark (25px/800) on the left, ink-2 links (15px/500) that turn ink on hover or when current, and a small primary Download button. Sticky on desktop. At 860px and below it is static and the links drop to a second, horizontally scrollable row with Pricing first, so the price link never scrolls out of view.

### Website Buttons
The app's buttons at page scale: 48px high, 16px/600, 10px radius, 0 22px padding, a 1px press-down.
- **Primary:** graphite fill with white text, inverted in dark mode; hover mixes 14% toward the ground. The hero button carries the price inside it at weight 500 and 72% opacity.
- **Quiet:** ink text with a 1px rule-strong inset ring and no fill; hover fills with the hover colour.
- **Small:** 36px high, 14px text, 8px radius; used in the nav.
- **Focus:** a 2px focus-colour outline at 3px offset.

### App Window (signature)
**The Real Capture Rule.** Every screenshot on the website is a real capture of the app holding synthetic demo data, shown inside the drawn window frame and captioned as a demo ("From a demo scan, not a real Mac."). Example sizes in the ledger carry the same note.

The frame is a 14px-radius clip on the sheet colour with the window shadow. Three traffic lights are drawn over the capture's top-left corner and sized in container units so they scale with the frame. Light and dark captures are swapped by colour scheme. At 700px and below the lights are removed and a tighter phone crop is served. The hero window rises 28px into place over 900ms on load (off under reduced motion). Captions are 13.5px in ink-3.

### Verdict Ledger
A list ruled like the app's item rows: a rule-strong line on top, then rows of 16px padding divided by 1px rules. Each row is a 600 name with a 15px ink-2 reason beneath, a verdict, and a condensed 26px size aligned right. The verdict is the app's dot plus word at 14px/600; on the website the "Check first" word is set in review-ink rather than ink-2, and the Keep ring is 2px. At 860px and below the verdict moves under the reason and the size spans both lines. A variant without sizes lists the three verdicts in articles.

### Storage Bar on phones
At 700px and below the storage screenshot is replaced by the bar drawn in markup: a 56px row of flat category blocks with 2px gaps and 4px corners, free space as a dashed outline, a bracket above labelling the System Data span, and a two-column legend of 10px squares with tabular sizes. It uses the category colours and carries the same demo caption.

### Comparison Table
Ruled, no fills: condensed 24px column heads over a rule-strong line, ink-2 row labels at weight 500, 1px rules between rows, tabular numbers, and StorageJanitor's own column at weight 600. A dated source line sits beneath in ink-3. At 700px and below each row becomes a block headed by its label in condensed 22px, with every value prefixed by its column name in ink-3.

### FAQ Row
A native disclosure. The question is 18px/600 with 18px padding and a drawn chevron on the right that turns over 160ms when open; the answer is ink-2, capped at 68ch. Rows are divided by 1px rules under a rule-strong top line, in a column up to 820px wide.

### Guide Link
A two-column ruled list of 600-weight links, each with a drawn chevron that slides 4px right and turns ink on hover. One column at 860px and below.

### Callout and Pitch
- **Caution callout:** 12px radius, 18px 20px padding, a 9% amber tint over the sheet with a 32% amber ring, ink text. Used only for a real caution.
- **Note:** the same shape on the band with a 1px rule ring, for a neutral aside.
- **Pitch:** the closing block on articles: 16px radius, 36px padding (26px 22px on small screens), band fill with a rule ring, an article heading, and left-aligned primary and quiet buttons with the terms line.
- **Inline code:** mono at 0.88em on the band with a rule ring and 5px radius.

## Do's and Don'ts

### Do:
- **Do** keep green for safe, amber for check first and red for danger, and choose category colours outside those hues.
- **Do** show every verdict as a dot plus its word.
- **Do** set figures and h1/h2 in Sofia Sans Extra Condensed 800, and everything else in the system font.
- **Do** use tabular numbers for every size and count.
- **Do** separate list rows with 1px rule hairlines and draw outlines as inset rings.
- **Do** name items in plain words first, with the path beneath in mono.
- **Do** define every colour for both light and dark themes through the `:root` custom properties.
- **Do** honour `prefers-reduced-motion`: all animation and transitions switch off.
- **Do** alternate website sections between the white ground and the cool-grey band, separated by 1px rules.
- **Do** show the app on the website as a real capture with synthetic demo data, inside the drawn window frame, with a caption saying it is a demo.
- **Do** keep website list and feature dots neutral (ink-3) so green stays free to mean safe.
- **Do** restack website comparison tables into labelled blocks under 700px instead of scrolling them sideways.

### Don't:
- **Don't** build dashboards of equal-weight tiles or cards; one figure leads each screen.
- **Don't** use glows, gradients or neon accents. The locked-space hatch is the only pattern fill.
- **Don't** put more than one large green figure on a screen, or use green for anything other than safe.
- **Don't** use uppercase outside storage-bar or treemap labels and the wordmark, and don't add eyebrow or kicker labels above headings.
- **Don't** add drop shadows to rows, suggestions or notices; shadows are only for the sheet, the selection bar and the website's app window frame.
- **Don't** use amber on the website for anything but a real caution; a neutral aside uses the note variant.
- **Don't** add icon-card grids, testimonials or mock screenshots to the website.
