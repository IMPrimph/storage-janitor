"""Generates the website into website/: every page, 404.html, sitemap.xml, robots.txt, llms.txt and favicon.svg.

Run: python3 scripts/build_website.py website
The output is committed; Vercel serves it as-is (no build step there). style.css, site.js, img/ and fonts/ are hand-kept.
"""
import datetime
import json
import os
import re
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "website")
BASE = "https://storage-janitor.vercel.app"
# When each page first went up. Never changes; a page not listed went up with the first set.
FIRST_PUBLISHED = "2026-10-01"
PUBLISHED = {
    "/guides/": "2026-10-13",
    "/clear-cache-on-mac/": "2026-10-13",
    "/time-machine-local-snapshots/": "2026-10-13",
    "/free-up-space-mac-developers/": "2026-10-13",
    "/about/": "2026-10-13",
    "/mac-run-out-of-application-memory/": "2026-11-01",
    "/delete-iphone-backups-on-mac/": "2026-11-01",
    "/photos-messages-storage-mac/": "2026-11-01",
}
# When each page's content last changed. Bump only the pages you edit: search engines read these dates.
LAST_MODIFIED = {
    "/": "2026-11-01",
    "/guides/": "2026-11-01",
    "/what-is-system-data-on-mac/": "2026-10-13",
    "/mac-storage-full/": "2026-11-01",
    "/clear-cache-on-mac/": "2026-11-01",
    "/time-machine-local-snapshots/": "2026-10-13",
    "/free-up-space-mac-developers/": "2026-11-01",
    "/storagejanitor-vs-daisydisk/": "2026-10-13",
    "/storagejanitor-vs-cleanmymac/": "2026-10-13",
    "/pricing/": "2026-11-01",
    "/what-it-touches/": "2026-11-01",
    "/about/": "2026-11-01",
    "/mac-run-out-of-application-memory/": "2026-11-01",
    "/delete-iphone-backups-on-mac/": "2026-11-01",
    "/photos-messages-storage-mac/": "2026-11-01",
}
# The key search engines use to check that a "this page changed" notice (IndexNow) really comes from this site.
# It is public by design: the same value is served at /<key>.txt. scripts/indexnow.sh sends the notices.
INDEXNOW_KEY = "e9c311cc61bb4d57b71834febad7fc13"
# When the competitor prices and features were last read from the linked sources.
COMPETITORS_CHECKED = "1 October 2026"
DAISYDISK_SITE = "https://daisydiskapp.com/"
CLEANMYMAC_STORE = "https://apps.apple.com/us/app/cleanmymac/id1339170533?mt=12"
DAISYDISK_PRICE = "$9.99 once, free trial, up to 5 personal Macs"
CLEANMYMAC_PRICE = "7-day free trial; $39.99 a year or $9.99 a month"
KEEP_EXCEPTION = "(except an app's own data when you uninstall that app)"
OG_ALT = "StorageJanitor: see what's filling your Mac, free up what's safe. The app window shows 12.4 GB safe to delete right now."
ONE_LINE = (
    "StorageJanitor is a Mac app that shows what is using your disk, explains each item in plain English "
    "(including System Data), says what is safe to delete, and removes only what you choose. "
    "Free to scan and to remove up to 2 GB in total; $9.99 once for the full version."
)


def long_date(iso_date):
    return datetime.date.fromisoformat(iso_date).strftime("%-d %B %Y")


def timestamp(iso_date):
    # Search engines ask for a time zone on dates in page data; the pages only carry a day.
    return iso_date + "T00:00:00+00:00"


def published(path):
    return PUBLISHED.get(path, FIRST_PUBLISHED)


MARK = (
    '<svg viewBox="0 0 64 64" aria-hidden="true"><rect width="64" height="64" rx="15" fill="#16181d"/>'
    '<rect x="8" y="21" width="20" height="22" rx="4" fill="#fff"/>'
    '<rect x="32" y="21" width="10" height="22" rx="4" fill="#8b8d98"/>'
    '<rect x="46" y="21" width="10" height="22" rx="4" fill="#3dd68c"/></svg>'
)

NAV = [
    ("/guides/", "Guides"),
    ("/storagejanitor-vs-daisydisk/", "vs DaisyDisk"),
    ("/storagejanitor-vs-cleanmymac/", "vs CleanMyMac"),
    ("/pricing/", "Pricing"),
]
# The guides, in reading order: (path, short name for lists, one line on what the page answers).
GUIDES = [
    ("/what-is-system-data-on-mac/", "What is System Data on Mac?", "What macOS puts in System Data, why it grows, and which parts are safe to delete."),
    ("/mac-storage-full/", "Mac storage full: what to remove first", "What to remove first when the disk is full, what to check, and what to leave alone."),
    ("/clear-cache-on-mac/", "How to clear the cache on a Mac", "Which caches are safe to delete, which hold things you'd miss, and how to clear each."),
    ("/time-machine-local-snapshots/", "Time Machine local snapshots", "What local snapshots are, when macOS removes them, and how to delete them yourself."),
    ("/mac-run-out-of-application-memory/", "Your system has run out of application memory", "What to do when a Mac shows this message, and how to find what is using the memory."),
    ("/delete-iphone-backups-on-mac/", "Delete old iPhone backups on a Mac", "How to find and remove backups in Finder, and what to check before you do."),
    ("/photos-messages-storage-mac/", "Photos and Messages taking up space", "How to make them smaller without losing what you want to keep."),
    ("/free-up-space-mac-developers/", "Free up space on a developer's Mac", "Xcode, Docker, package caches, build folders and AI models: what is safe and what isn't."),
]
COMPARISONS = [
    ("/storagejanitor-vs-daisydisk/", "StorageJanitor vs DaisyDisk", "A disk map against an explainer. Both $9.99 once."),
    ("/storagejanitor-vs-cleanmymac/", "StorageJanitor vs CleanMyMac", "One job for a one-time price, against an all-in-one suite."),
]
FOOT = [
    ("Guides", [(href, name) for href, name, _ in GUIDES]),
    ("Compare", [(href, name) for href, name, _ in COMPARISONS]),
    (
        "Product",
        [("/#how", "How it works"), ("/pricing/", "Pricing"), ("/what-it-touches/", "What it touches"), ("/about/", "About")],
    ),
]


# The demo disk, drawn natively: the bar that opens the homepage, and the bar phones get where a
# screenshot of the storage screen would be unreadable.
DISK = [
    ("Photos & videos", 52.3, "#CF3897", False), ("Documents", 28.6, "#978365", False),
    ("Applications", 21.4, "#3E63DD", False), ("iPhone & iPad backups", 18.9, "#5B5BD6", False),
    ("Mail & Messages", 9.8, "#0D7D72", False), ("Downloads", 7.4, "#EF5F00", False),
    ("Music & podcasts", 6.1, "#8E4EC6", False), ("Other home files", 5.0, "#C9A988", False),
    ("iCloud & cloud drives", 4.2, "#0D74CE", False), ("Trash", 3.7, "#AD7F58", False),
    ("App data", 22.6, "#5B5A63", True), ("App caches", 13.1, "#77757F", True),
    ("System files", 9.4, "#46454D", True), ("Logs", 1.3, "#9C9AA4", True),
    ("macOS", 9.9, "#26252B", False),
]
DISK_FREE = 31.4
# Category blocks pale enough to need dark lettering (the same pairs as src/rooms.ts).
DARK_LETTERING = {"#C9A988": "#2A1D12", "#9C9AA4": "#18171C", "#978365": "#18171C"}

DEMO_CAPTION = "From a demo scan, not a real Mac."
# The home screen capture shows suggestion lists the free version keeps closed.
FULL_VERSION_CAPTION = DEMO_CAPTION + " Shown: the full version."
MEASURED_CAPTION = DEMO_CAPTION + " Measured from the files, so it won't match System Settings exactly."


def disk_block(name, size, color, kind=""):
    # Every block carries its name and size; the stylesheet shows them only where the block is wide enough.
    return (
        f'<span class="block{kind}" style="--size:{size};--fill:{color};--ink:{DARK_LETTERING.get(color, "#FFFFFF")}">'
        f"<span><b>{name}</b><i>{size} GB</i></span></span>"
    )


def disk_bar(live=False):
    system = [part for part in DISK if part[3]]
    system_total = sum(size for _, size, _, _ in system)
    first = DISK.index(system[0])
    before = "".join(disk_block(name, size, color) for name, size, color, _ in DISK[:first])
    parts = "".join(disk_block(name, size, color, " part") for name, size, color, _ in system)
    after = "".join(
        disk_block(name, size, color, " macos" if name == "macOS" else "") for name, size, color, _ in DISK[first + len(system) :]
    )
    bar = (
        f'<div class="disk-bar" role="img" aria-label="A 245 GB disk as one bar. System Data, {system_total:.1f} GB, is split into '
        f'app data, app caches, system files and logs.">{before}'
        f'<span class="system" style="--size:{system_total:.1f}">'
        f'<span class="system-bracket"><span>What macOS calls System Data</span></span>'
        f'<span class="system-one"><span><b>System Data</b><i>{system_total:.1f} GB</i></span></span>{parts}</span>'
        f'{after}<span class="block free" style="--size:{DISK_FREE}"><span><b>Free</b><i>{DISK_FREE} GB</i></span></span></div>'
    )
    if not live:
        # Name the three largest blocks and every System Data part; the rest are slivers.
        legend = "".join(
            f'<li><span class="chip" style="background:{color}"></span>{name} <b>{size} GB</b></li>'
            for name, size, color, _ in DISK[:3] + system
        )
        return f'<figure class="disk">{bar}<ul class="disk-legend">{legend}</ul><figcaption>{MEASURED_CAPTION}</figcaption></figure>'
    figures = "".join(
        f'<li><span class="chip" style="background:{color}"></span>{name}<b>{size} GB</b></li>' for name, size, color, _ in system
    )
    # The switch needs the script, so it starts hidden; without it the bar simply stays opened up.
    return (
        f'<figure class="disk disk-live" data-disk>{bar}'
        '<div class="wrap disk-foot">'
        '<div class="switch" role="group" aria-label="Show System Data as" hidden>'
        '<button type="button" data-view="closed" aria-pressed="false">In macOS</button>'
        '<button type="button" data-view="open" aria-pressed="true">In StorageJanitor</button></div>'
        f'<div class="disk-readout"><ul class="disk-parts">{figures}</ul>'
        f'<p class="disk-one"><span class="chip"></span>System Data<b>{system_total:.1f} GB</b></p></div></div>'
        f'<figcaption class="wrap">{MEASURED_CAPTION}</figcaption></figure>'
    )


# The two phone crops are tighter captures of the same screens, taken in a 584-wide window.
PHONE_CROP = {"home": (1040, 1320), "review": (1088, 1360)}


def picture(name, alt, width, height, phone=None, eager=False):
    loading = 'fetchpriority="high"' if eager else 'loading="lazy" decoding="async"'
    phone_sources = ""
    if phone:
        phone_width, phone_height = PHONE_CROP[phone]
        phone_sources = (
            f'<source srcset="/img/{phone}-phone-dark.webp" media="(max-width: 700px) and (prefers-color-scheme: dark)" '
            f'width="{phone_width}" height="{phone_height}" />'
            f'<source srcset="/img/{phone}-phone-light.webp" media="(max-width: 700px)" width="{phone_width}" height="{phone_height}" />'
        )
    return (
        f"<picture>{phone_sources}"
        f'<source srcset="/img/{name}-dark.webp" media="(prefers-color-scheme: dark)" width="{width}" height="{height}" />'
        f'<img src="/img/{name}-light.webp" width="{width}" height="{height}" alt="{alt}" {loading} /></picture>'
    )


def live_window(name, alt):
    """The app's window that site.js turns into the working demo (/demo/) on screens wide enough for it."""
    return (
        f'<figure class="shot"><div class="window" data-demo="/demo/">{picture(name, alt, 2240, 1440, name, True)}</div>'
        f"<figcaption>{FULL_VERSION_CAPTION}</figcaption></figure>"
    )


def window(name, alt, eager=False, caption=DEMO_CAPTION):
    """A whole-window capture inside the drawn Mac window frame."""
    # The storage screen has no phone crop: phones get the natively drawn bar instead.
    phone = name if name in PHONE_CROP else None
    figure = (
        f'<figure class="shot{"" if phone else " wide-only"}"><div class="window">'
        f"{picture(name, alt, 2240, 1440, phone, eager)}</div><figcaption>{caption}</figcaption></figure>"
    )
    return figure if phone else figure + disk_bar()


def cut(name, alt, width, height, phone=None, caption=DEMO_CAPTION):
    """A part cut out of a whole-window capture (img/<name>-*.webp), shown without the window frame."""
    return (
        f'<figure class="shot shot-{name}{"" if phone else " wide-only"}"><div class="cut">'
        f"{picture(name, alt, width, height, phone)}</div><figcaption>{caption}</figcaption></figure>"
    )


TERMS = (
    '<ul class="terms"><li><b>Free</b> to scan and to remove up to 2 GB in total</li>'
    "<li><b>$9.99 once</b> for the full version</li><li>For <b>Apple Silicon</b> Macs</li></ul>"
)
# TODO(launch): the app isn't released and nothing can be bought yet (decided 2026-11-01). At launch, make
# `get_button` a link to the download, put downloadUrl and offers back in APP_SCHEMA, and drop COMING_SOON.
COMING_SOON = '<p class="caveat">Coming soon: not available to download yet. Prices are what it will cost at launch.</p>'


def get_button(extra_class=""):
    """Where the Download button goes: says it's coming, and isn't a link, because there is nothing to link to."""
    classes = f"button button-primary button-soon {extra_class}".strip()
    return f'<span class="{classes}">Coming soon</span>'


def download_block(secondary=None):
    second = f'<a class="button button-quiet" href="{secondary[0]}">{secondary[1]}</a>' if secondary else ""
    return (
        f'<div class="actions">{get_button()}{second}</div>'
        + TERMS
        + COMING_SOON
    )


def closing(heading, text, secondary=None):
    """The graphite band that ends every page: one more plain offer of the download."""
    strip = "".join(f'<span style="flex:{size};background:{color}"></span>' for _, size, color, _ in DISK)
    return f"""      <section class="closing stage">
        <div class="closing-strip" aria-hidden="true">{strip}<span class="free" style="flex:{DISK_FREE}"></span></div>
        <div class="wrap">
          <h2>{heading}</h2>
          <p class="closing-lead">{text}</p>
          {download_block(secondary)}
        </div>
      </section>"""


def faq_html(items):
    rows = "".join(
        f"<details><summary>{item[0]}</summary><p>{' '.join(item[1:])}</p></details>"
        for item in items
    )
    return f'<div class="faq">{rows}</div>'


def strip_tags(text):
    out, inside = [], False
    for char in text:
        if char == "<":
            inside = True
        elif char == ">":
            inside = False
        elif not inside:
            out.append(char)
    return "".join(out)


def faq_schema(items):
    return {
        "@type": "FAQPage",
        "mainEntity": [
            {"@type": "Question", "name": item[0], "acceptedAnswer": {"@type": "Answer", "text": strip_tags(item[1])}}
            for item in items
        ],
    }


# One description of who publishes the site, of the site and of the app, shared by every page through these ids.
ORGANIZATION_ID = BASE + "/#organization"
WEBSITE_ID = BASE + "/#website"
APP_ID = BASE + "/#app"
ORGANIZATION = {
    "@type": "Organization",
    "@id": ORGANIZATION_ID,
    "name": "StorageJanitor",
    "url": BASE + "/",
    "logo": {"@type": "ImageObject", "url": BASE + "/apple-touch-icon.png", "width": 180, "height": 180},
}
WEBSITE = {
    "@type": "WebSite",
    "@id": WEBSITE_ID,
    "name": "StorageJanitor",
    "url": BASE + "/",
    "inLanguage": "en",
    "publisher": {"@id": ORGANIZATION_ID},
}
# No rating or review is listed because none exists. Google only shows its app result with one, so this
# describes the app to search engines without earning that result; never add a made-up rating to get it.
APP_SCHEMA = {
    "@type": "SoftwareApplication",
    "@id": APP_ID,
    "name": "StorageJanitor",
    "applicationCategory": "UtilitiesApplication",
    "operatingSystem": "macOS",
    "processorRequirements": "Apple silicon (M1 or later)",
    "description": ONE_LINE,
    "url": BASE + "/",
    "image": BASE + "/og.png",
    "screenshot": [BASE + "/img/home-light.webp", BASE + "/img/space-light.webp", BASE + "/img/review-light.webp"],
    "featureList": [
        "Scans the whole internal disk",
        "Splits System Data into app data, caches, system files and logs",
        "A verdict and a reason on every item: Safe to delete, Check first or Keep",
        "Recognizes developer tools: Xcode, Docker, package caches, build folders and AI model stores",
        "Shows the full list before anything is removed",
        "Moves anything you might want to the Trash instead of deleting it",
        "Keeps a history of every removal",
        "No account and no telemetry",
    ],
    "publisher": {"@id": ORGANIZATION_ID},
}


def breadcrumbs(path, crumb):
    return {
        "@type": "BreadcrumbList",
        "itemListElement": [
            {"@type": "ListItem", "position": 1, "name": "StorageJanitor", "item": BASE + "/"},
            {"@type": "ListItem", "position": 2, "name": crumb, "item": BASE + path},
        ],
    }


def label_cells(html):
    import re

    def label_table(match):
        table = match.group(0)
        labels = re.findall(r"<th>(.*?)</th>", table.split("</thead>")[0])[1:]

        def label_row(row):
            cells = iter(labels)
            return re.sub(r"<td", lambda cell: f'<td data-label="{next(cells, "")}"', row.group(0))

        head, body = table.split("</thead>")
        # Screen readers need to know which way each heading cell reads; the empty corner cell is no heading at all.
        head = head.replace("<th></th>", "<td></td>").replace("<th>", '<th scope="col">')
        body = re.sub(r"<tr>.*?</tr>", label_row, body, flags=re.S).replace("<th>", '<th scope="row">')
        return head + "</thead>" + body

    return re.sub(r"<table[^>]*>.*?</table>", label_table, html, flags=re.S)


def page(path, title, description, body, schema, ending, current=None, og_type="website", listed=True):
    """Writes one page. `ending` is the closing band's heading, text and optional second button.
    `schema` is what this page adds to the shared description of the publisher, the site and the page itself."""
    assert len(description) <= 160, f"{path}: meta description is {len(description)} characters, over 160"
    assert len(title) <= 70, f"{path}: title is {len(title)} characters, over 70"
    url = BASE + path
    web_page = {
        "@type": "WebPage",
        "@id": url + "#webpage",
        "url": url,
        "name": title,
        "description": description,
        "inLanguage": "en",
        "isPartOf": {"@id": WEBSITE_ID},
        "about": {"@id": APP_ID},
        "primaryImageOfPage": {"@type": "ImageObject", "url": BASE + "/og.png", "width": 1200, "height": 630},
    }
    if path in LAST_MODIFIED:
        web_page["datePublished"] = timestamp(published(path))
        web_page["dateModified"] = timestamp(LAST_MODIFIED[path])
    schema = [ORGANIZATION, WEBSITE, web_page] + schema
    if APP_SCHEMA not in schema:
        schema.append(APP_SCHEMA)
    # A page that is not listed (the "not found" page) is kept out of search results and has no address of its own.
    robots = "index, follow, max-image-preview:large, max-snippet:-1, max-video-preview:-1" if listed else "noindex, follow"
    canonical = f'<link rel="canonical" href="{url}" />' if listed else ""
    article_dates = (
        f'<meta property="article:published_time" content="{timestamp(published(path))}" />\n'
        f'    <meta property="article:modified_time" content="{timestamp(LAST_MODIFIED[path])}" />'
        if og_type == "article"
        else ""
    )
    links = "".join(
        f'<a href="{href}"{" aria-current=\"page\"" if href == current else ""}>{label}</a>' for href, label in NAV
    )
    foot = "".join(
        f'<nav aria-label="{group}"><p class="footer-title">{group}</p>'
        + "".join(f'<a href="{href}">{label}</a>' for href, label in group_links)
        + "</nav>"
        for group, group_links in FOOT
    )
    graph = json.dumps({"@context": "https://schema.org", "@graph": schema}, indent=2)
    html = f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{title}</title>
    <meta name="description" content="{description}" />
    {canonical}
    <meta name="robots" content="{robots}" />
    <meta name="theme-color" content="#0b3b2c" />
    <link rel="icon" href="/favicon.ico" sizes="32x32" />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
    <meta property="og:site_name" content="StorageJanitor" />
    <meta property="og:title" content="{title}" />
    <meta property="og:description" content="{description}" />
    <meta property="og:type" content="{og_type}" />
    <meta property="og:url" content="{url}" />
    <meta property="og:locale" content="en_US" />
    <meta property="og:image" content="{BASE}/og.png" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta property="og:image:alt" content="{OG_ALT}" />
    {article_dates}
    <meta name="twitter:card" content="summary_large_image" />
    <meta name="twitter:title" content="{title}" />
    <meta name="twitter:description" content="{description}" />
    <meta name="twitter:image" content="{BASE}/og.png" />
    <meta name="twitter:image:alt" content="{OG_ALT}" />
    <script type="application/ld+json">
{graph}
    </script>
    <link rel="preload" href="/fonts/bricolage-grotesque-latin-wght-normal.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/style.css" />
    <script>document.documentElement.className = "js";</script>
    <script src="/site.js" defer onerror="document.documentElement.className = ''"></script>
  </head>
  <body>
    <a class="skip" href="#main">Skip to content</a>
    <header class="nav stage" data-nav>
      <div class="wrap nav-inner">
        <a class="brand" href="/">{MARK}StorageJanitor</a>
        <nav class="nav-links" id="nav-links" aria-label="Main">{links}</nav>
        {get_button("button-small")}
        <button class="nav-toggle" type="button" aria-expanded="false" aria-controls="nav-links" hidden><span aria-hidden="true"></span><b>Menu</b></button>
      </div>
    </header>
    <main id="main">
{body}
{closing(*ending)}
    </main>
    <footer class="footer stage">
      <div class="wrap footer-inner">
        <div class="footer-about">
          <a class="brand" href="/">{MARK}StorageJanitor</a>
          <p>A storage explainer for Apple Silicon Macs. Free to scan; $9.99 once for the full version. Nothing leaves your Mac.</p>
        </div>
        {foot}
      </div>
    </footer>
  </body>
</html>
"""
    html = label_cells(html)
    target = os.path.join(OUT, path.strip("/"), "index.html") if listed else os.path.join(OUT, path.strip("/"))
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, "w") as handle:
        handle.write(html)


def with_heading_ids(content):
    """Gives every h2 an id, and returns the (id, text) pairs for the page's contents list."""
    headings = []

    def identify(match):
        anchor = re.sub(r"[^a-z0-9]+", "-", strip_tags(match.group(1)).lower()).strip("-")
        headings.append((anchor, strip_tags(match.group(1))))
        return f'<h2 id="{anchor}">{match.group(1)}</h2>'

    return re.sub(r"<h2>(.*?)</h2>", identify, content), headings


def steps(items):
    """A numbered list of steps. Each item is (what to do, the detail)."""
    return '<ol class="steps">' + "".join(f"<li><strong>{step}</strong> {detail}</li>" for step, detail in items) + "</ol>"


def how_to_schema(name, items):
    # The same steps the page shows, word for word, so the page data never says more than the page.
    return {
        "@type": "HowTo",
        "name": name,
        "step": [
            {"@type": "HowToStep", "position": position, "name": strip_tags(step).rstrip("."), "text": strip_tags(f"{step} {detail}")}
            for position, (step, detail) in enumerate(items, 1)
        ],
    }


def read_next(path):
    """Other pages worth reading after this one: other guides for a guide, the guides and the other comparison otherwise."""
    others = [entry for entry in GUIDES if entry[0] != path]
    if path not in [href for href, _, _ in GUIDES]:
        others = others[:2] + [entry for entry in COMPARISONS if entry[0] != path][:1]
    links = "".join(f'<a href="{href}">{name}</a>' for href, name, _ in others[:4])
    return f'          <h2>Read next</h2>\n          <div class="guides wide">{links}</div>'


def article(path, title, description, h1, answer, content, faqs, crumb, ending, in_short=None, how_to=None, kind="Article"):
    """A reading page: a direct answer first, then the detail, then questions. `in_short` is the answer as a few
    points; `how_to` is (name, steps) when the page is mainly a set of steps."""
    if in_short:
        points = "".join(f"<li>{point}</li>" for point in in_short)
        content = f'          <h2>In short</h2>\n          <ul class="in-short">{points}</ul>\n' + content
    content, headings = with_heading_ids(content)
    questions = f'          <h2 id="questions">Questions people ask</h2>\n          {faq_html(faqs)}\n' if faqs else ""
    listed_headings = headings + ([("questions", "Questions people ask")] if faqs else [])
    contents = "".join(f'<li><a href="#{anchor}">{text}</a></li>' for anchor, text in listed_headings)
    modified = LAST_MODIFIED[path]
    body = f"""      <header class="article-head stage">
        <div class="wrap">
          <nav class="crumbs" aria-label="Breadcrumb"><a href="/">StorageJanitor</a><span aria-current="page">{crumb}</span></nav>
          <h1>{h1}</h1>
          <p class="answer">{answer}</p>
          <p class="updated"><span>Updated <time datetime="{modified}">{long_date(modified)}</time></span><a href="/">What is StorageJanitor?</a></p>
        </div>
      </header>
      <div class="wrap article-grid">
        <aside class="toc">
          <nav aria-label="On this page">
            <p class="toc-title">On this page</p>
            <ol>{contents}</ol>
          </nav>
          <div class="toc-get">
            <p><b>StorageJanitor</b> is free to scan, and $9.99 once for the full version.</p>
            {get_button("button-small")}
          </div>
        </aside>
        <article class="article">
{content}
{questions}{read_next(path)}
        </article>
      </div>"""
    url = BASE + path
    schema = [
        {
            "@type": kind,
            "@id": url + "#article",
            "headline": h1,
            "description": description,
            "datePublished": timestamp(published(path)),
            "dateModified": timestamp(modified),
            "image": BASE + "/og.png",
            "inLanguage": "en",
            "author": {"@id": ORGANIZATION_ID},
            "publisher": {"@id": ORGANIZATION_ID},
            "mainEntityOfPage": {"@id": url + "#webpage"},
        },
        breadcrumbs(path, crumb),
        APP_SCHEMA,
    ]
    if faqs:
        schema.append(faq_schema(faqs))
    if how_to:
        schema.append(how_to_schema(*how_to))
    page(path, title, description, body, schema, (*ending, ("/", "See how it works")), current=path, og_type="article")


# The app's rules stay private (owner, 2026-11-01): no page may list or quote them. This is read only for the
# verdict labels in the two short lists on the home page.
KNOWLEDGE = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "core", "src", "locations.json")))
VERDICT_WORD = {"safe": "Safe to delete", "review": "Check first", "keep": "Keep"}


def plain_verdicts(rows):
    """A short list in plain words: (what, why, verdict). Never paths, and never the rules themselves."""
    return '<ul class="ledger verdicts wide">' + "".join(
        f'<li><span class="ledger-name">{name}<span class="ledger-why">{why}</span></span>'
        f'<span class="verdict {verdict}">{VERDICT_WORD[verdict]}</span></li>'
        for name, why, verdict in rows
    ) + "</ul>"


# ── Home ────────────────────────────────────────────────────────────────
HOME_FAQ = [
    ("What does StorageJanitor do?", ONE_LINE),
    (
        "What is System Data on a Mac?",
        "System Data is the label macOS gives to everything it can't sort into another category: app data, caches, "
        "logs and system files. StorageJanitor splits it into those parts and lists the biggest items in each.",
        '<a href="/what-is-system-data-on-mac/">Read the full explanation</a>.',
    ),
    (
        "Will it delete my files?",
        "Only what you select. Before anything is removed you see the full list with sizes. Caches, logs and "
        "what is already in your Trash are deleted. Everything else goes to the Trash. "
        "Items marked Keep, such as your Photos library and Messages history, can't be selected. The one "
        "exception: when you uninstall an app, that app's own data goes to the Trash with it.",
    ),
    (
        "How do I get something back after removing it?",
        "If it went to the Trash, open the Trash from the Dock and drag it back to where it was; History in the "
        "app shows where each item used to be. Caches, logs and items that were already in the Trash are deleted "
        "for good and can't be restored. Apps rebuild their caches and logs on their own.",
    ),
    (
        "How much does it cost?",
        "Scanning is free, and so is removing up to 2 GB in total. The full version is $9.99, paid once: it "
        "removes the limit and adds the fixes for snapshots and the Spotlight index, every suggestion list, what "
        "grew since an earlier scan, and the low-disk warning. There is no subscription and no account.",
    ),
    (
        "Do I need to be technical to use it?",
        "No. Every item has a plain name, a verdict and a reason, and nothing is removed until you have seen the "
        "list.",
    ),
    (
        "Does it help with developer tools?",
        "Yes. It recognizes Xcode build files and simulators, Docker, the npm, Yarn, pip, uv and Homebrew caches, "
        "node_modules and other build folders, and AI model stores such as Hugging Face and Ollama, each with a "
        "verdict.",
        '<a href="/free-up-space-mac-developers/">What is safe to delete on a developer\'s Mac</a>.',
    ),
    ("How long does a scan take?", "Usually under a minute for the whole internal disk."),
    (
        "Which Macs does it work on?",
        "Macs with Apple Silicon (M1 and later). It scans the internal disk; external drives aren't supported.",
    ),
    (
        "Why does it ask for Full Disk Access?",
        "macOS keeps some folders private, including Photos, Mail and Messages. With Full Disk Access the app can "
        "read their sizes. It never opens the contents of your files, and it still works without the permission; "
        "it then shows that space as not checked.",
    ),
    (
        "Does it send anything from my Mac?",
        "No. There is no account and no telemetry. The only network request is the check for app updates.",
    ),
    ("When can I download it?", "Soon. StorageJanitor isn't available to download yet, and this page will have the download when it is."),
    (
        "How do I uninstall StorageJanitor?",
        "If you turned on the low-disk warning, turn it off in Settings first. Then drag StorageJanitor from "
        "Applications to the Trash. To remove its own files too (the removal history, your license key and the "
        "sizes from past scans), delete the folder <code>~/Library/Application Support/StorageJanitor</code>. One small "
        "note stays on the Mac: how much of the free allowance has been used, so that reinstalling doesn't reset it.",
    ),
    (
        "How is it different from DaisyDisk and CleanMyMac?",
        "DaisyDisk shows a map of your disk, protects system files and leaves the rest for you to judge. "
        "CleanMyMac is an all-in-one suite that also covers malware and performance, sold by subscription or as a "
        "one-time purchase that covers one major version. StorageJanitor does one job: it explains "
        "each item, gives it a verdict, and removes what you choose, for a one-time price.",
        'See <a href="/storagejanitor-vs-daisydisk/">vs DaisyDisk</a> and '
        '<a href="/storagejanitor-vs-cleanmymac/">vs CleanMyMac</a>.',
    ),
]

# The example rows under "Every item gets a verdict". Sizes are the demo scan's.
LEDGER = [
    ("Chrome cache", "Chrome downloads it again as you browse. Bookmarks, passwords and history are stored elsewhere.", "safe", 4.6),
    ("Logs", "Diagnostic records apps write. Only useful when reporting a problem to a developer.", "safe", 1.0),
    ("iPhone backup", "Often safe if the phone also backs up to iCloud. Goes to the Trash, so you can get it back.", "review", 18.9),
    ("Left behind by a deleted app", "Settings and caches from an app that is no longer on this Mac. Goes to the Trash.", "review", 1.2),
    ("Photos library", "Your photos and videos. StorageJanitor never removes it.", "keep", 48.2),
    ("Messages attachments", "Photos and files from your conversations. Never removed.", "keep", 7.6),
]


def ledger_row(name, why, verdict, size):
    # Like the app: a row marked Keep has no checkbox at all.
    cells = (
        f'<span class="ledger-name">{name}<span class="ledger-why">{why}</span></span>'
        f'<span class="verdict {verdict}">{VERDICT_WORD[verdict]}</span><span class="ledger-size">{size} GB</span>'
    )
    if verdict == "keep":
        return f'<li><div class="ledger-row"><span class="tick"></span>{cells}</div></li>'
    ticked = " checked" if verdict == "safe" else ""
    return (
        f'<li><label class="ledger-row"><span class="tick"><input type="checkbox" data-verdict="{verdict}" '
        f'data-size="{size}"{ticked} /></span>{cells}</label></li>'
    )


# The two kinds of full Mac, each as a short list of what the app finds there. A row names the rule its verdict
# comes from; build folders such as node_modules are found by their shape, so that row states its verdict itself.
ANY_MAC = [
    ("Photos library", "~/Pictures/Photos Library.photoslibrary"),
    ("Messages and their attachments", "~/Library/Messages"),
    ("iPhone and iPad backups", "~/Library/Application Support/MobileSync/Backup"),
    ("Downloads and old installers", "~/Downloads"),
    ("Apps you no longer open", "/Applications"),
    ("Browser caches", "~/Library/Caches/Google/Chrome"),
]
DEVELOPER_MAC = [
    ("Xcode build files", "~/Library/Developer/Xcode/DerivedData"),
    ("npm, Yarn, pip and uv caches", "~/.npm/_cacache"),
    ("Homebrew downloads", "~/Library/Caches/Homebrew"),
    ("node_modules in old projects", "review"),
    ("Docker's disk", "~/Library/Containers/com.docker.docker"),
    ("AI models from Hugging Face and Ollama", "~/.cache/huggingface"),
]


def audience(heading, text, rows, link):
    by_path = {location["path"]: location["verdict"] for location in KNOWLEDGE["locations"]}
    lines = "".join(
        f'<li><span class="ledger-name">{name}</span>'
        f'<span class="verdict {by_path.get(source, source)}">{VERDICT_WORD[by_path.get(source, source)]}</span></li>'
        for name, source in rows
    )
    return f"""<div class="audience">
              <h3>{heading}</h3>
              <p>{text}</p>
              <ul class="ledger verdicts">{lines}</ul>
              <div class="guides"><a href="{link[0]}">{link[1]}</a></div>
            </div>"""


def plans():
    """The free and the full version side by side. Free is drawn like free space in the bar: a dashed outline."""
    free = [
        "Scan the whole disk, with the System Data breakdown",
        "A verdict and a reason on every item",
        "The Trash and installer suggestion lists",
        "Remove up to 2 GB in total, one time, including uninstalling apps",
    ]
    full = [
        "Removal with no limit",
        "Fixes for snapshots and the Spotlight index",
        "Every suggestion list: old backups, large old files, unused apps, leftovers, developer files and build folders",
        "What grew since an earlier scan",
        "A low-disk warning",
    ]
    listed = lambda items: "".join(f"<li>{item}</li>" for item in items)
    return f"""<div class="plans">
            <section class="plan plan-free">
              <h3>Free</h3>
              <p class="plan-price">$0</p>
              <p class="plan-sum">See everything on your disk, and try removal.</p>
              <ul>{listed(free)}</ul>
            </section>
            <section class="plan plan-full stage">
              <h3>Full version</h3>
              <p class="plan-price">$9.99<small>once</small></p>
              <p class="plan-sum">Everything in Free, and:</p>
              <ul>{listed(full)}</ul>
            </section>
          </div>"""


home_body = f"""      <section class="hero stage">
        <div class="wrap">
          <h1><span>See what's filling your Mac.</span> <span>Free up what's safe.</span></h1>
          <div class="hero-row">
            <p class="hero-lead">StorageJanitor scans your whole disk, explains every big item in plain English, System Data included, and removes only what you choose.</p>
            <div class="hero-get">
              {download_block(("#how", "See how it works"))}
            </div>
          </div>
        </div>
      </section>
      <div class="hero-shot">
        <div class="wrap">
          {live_window("home", "StorageJanitor showing 12.4 GB safe to delete right now, with the space macOS uses without showing you listed beneath")}
        </div>
      </div>

      <section class="section" id="how">
        <div class="wrap">
          <div class="section-head">
            <h2>The first screen is an answer.</h2>
            <p class="section-lead">One scan of the whole internal disk, usually under a minute. Then one figure: how much is safe to delete right now, with one button to free it.</p>
          </div>
          <ul class="points points-row">
            <li><b>Only what rebuilds itself</b>The figure counts caches, logs and build files. Apps rebuild them when they need them, so nothing of yours is lost.</li>
            <li><b>More you could free</b>Below it come suggestions: device backups, large old files, unused apps, installers and data left by deleted apps. Each has a size and a reason.</li>
            <li><b>Space macOS doesn't show you</b>Local Time Machine snapshots and an oversized Spotlight index are shown and explained. The full version fixes them for you.</li>
          </ul>
        </div>
      </section>

      <section class="section joined" id="for">
        <div class="wrap">
          <div class="section-head">
            <h2>For any Mac, and for a developer's Mac.</h2>
            <p class="section-lead">A Mac fills up in two ways: with years of your own things, or with copies your tools keep and never show you. StorageJanitor reads both, and treats them differently.</p>
          </div>
          <div class="audiences">
            {audience("On any Mac", "Most of it is yours: photos, messages, backups, downloads. The app says what each one is and how to make it smaller, and anything you choose to remove goes to the Trash. Only caches are deleted.", ANY_MAC, ("/mac-storage-full/", "Mac storage full: what to remove first"))}
            {audience("On a developer's Mac", "Build files, package caches, containers and models. Much of it rebuilds itself and can be deleted outright. Where deleting the folder would cost you something, the app says so and names the safer command.", DEVELOPER_MAC, ("/free-up-space-mac-developers/", "Free up space on a developer's Mac"))}
          </div>
        </div>
      </section>

      <section class="section band" id="system-data">
        <div class="wrap">
          <div class="section-head">
            <h2>System Data, opened up.</h2>
            <p class="section-lead">macOS shows System Data as one grey block with no way in. StorageJanitor splits it into app data, caches, system files and logs, then lists the biggest things on your Mac with what each one is.</p>
          </div>
        </div>
        {disk_bar(live=True)}
      </section>

      <section class="section">
        <div class="wrap split">
          <div class="split-text">
            <h2>Every gigabyte gets a name.</h2>
            <p class="section-lead">One bar for the whole disk, sorted into categories. Under it, the biggest things on your Mac, whatever folder they're in.</p>
            <ul class="points">
              <li><b>The whole disk adds up</b>Every gigabyte lands in a named category. Space the app couldn't read is shown as such, not hidden.</li>
              <li><b>Plain names, not folder paths</b>"Chrome cache" and "iPhone backup", with the real path one click away.</li>
              <li><b>Measured the way Finder measures</b>Sizes are bytes on disk, in decimal GB. The System Data figure is added up from the files themselves, so it won't match System Settings exactly.</li>
            </ul>
          </div>
          {cut("pane", "The What's using space screen: 214 GB used of 245 GB, a storage bar split into categories with System Data labelled at 46.4 GB, and a list of the biggest items with a verdict on each", 1728, 1440)}
        </div>
      </section>

      <section class="section band">
        <div class="wrap">
          <div class="section-head">
            <h2>Is it safe to delete? Every item gets a verdict.</h2>
            <p class="section-lead">You shouldn't need to know what a folder is to decide about it. Each item says what it is, why it is or isn't safe to remove, and what happens if you do.</p>
          </div>
          <div class="verdict-demo">
            <dl class="verdict-key">
              <div><dt><span class="verdict safe">Safe to delete</span></dt><dd>Apps rebuild it, or it was already in your Trash. It is deleted, or moved to the Trash if you'd rather be able to undo it.</dd></div>
              <div><dt><span class="verdict review">Check first</span></dt><dd>You might want it. It only ever moves to the Trash, where you can drag it back out.</dd></div>
              <div><dt><span class="verdict keep">Keep</span></dt><dd>Your files, app data and system files. It can't be selected. The one exception: uninstalling an app takes that app's own data to the Trash with it.</dd></div>
            </dl>
            <div class="tryout" data-tryout>
              <ul class="ledger">{"".join(ledger_row(*row) for row in LEDGER)}</ul>
              <p class="tryout-sum" aria-live="polite" hidden><span>Frees now<b data-now></b></span><span>Moves to the Trash<b data-trash></b></span></p>
              <p class="ledger-note">Example sizes from a demo scan; yours will differ. Ticking a box here changes nothing on your Mac.</p>
            </div>
          </div>
        </div>
      </section>

      <section class="section">
        <div class="wrap split split-flip">
          {cut("sheet", "The review sheet: Free up 7.8 GB? It lists each item that will be deleted with its plain name, path and size, notes that Google Chrome is open, and offers to move everything to the Trash instead", 1238, 1342, phone="review")}
          <div class="split-text">
            <h2>Nothing is removed without you seeing it first.</h2>
            <p class="section-lead">One button frees everything marked safe. Before it runs, you get the exact list.</p>
            <ul class="points">
              <li><b>Deleted, or moved to the Trash</b>Caches, logs and what is already in your Trash are deleted. Everything else is moved to the Trash, where you can drag it back out; the space is freed when you empty it.</li>
              <li><b>Open apps are left alone</b>If StorageJanitor can see that an app is open, its files are skipped until you quit it.</li>
              <li><b>A record of every removal</b>History lists what was removed, when, and where it was.</li>
              <li><b>Clear about what it touches</b><a href="/what-it-touches/">What it removes and what it leaves alone</a>, in plain words.</li>
              <li><b>Nothing leaves your Mac</b>No account and no telemetry. The only network request is the update check. The sizes from your last few scans are kept on your Mac, so it can show what grew.</li>
            </ul>
          </div>
        </div>
      </section>

      <section class="section band">
        <div class="wrap">
          <div class="section-head">
            <h2>How it compares.</h2>
            <p class="section-lead">Two well-known Mac storage apps, and where StorageJanitor differs. Their columns say only what their own pages say, checked {COMPETITORS_CHECKED}.</p>
          </div>
          <div class="table-scroll">
            <table class="ours-first">
              <thead><tr><th></th><th>StorageJanitor</th><th>DaisyDisk</th><th>CleanMyMac</th></tr></thead>
              <tbody>
                <tr><th>Price</th><td class="ours">Free to scan; $9.99 once for everything</td><td>{DAISYDISK_PRICE}</td><td>{CLEANMYMAC_PRICE}</td></tr>
                <tr><th>What it is</th><td class="ours">Storage explainer with safe removal</td><td>Visual disk map</td><td>All-in-one cleaning, malware and performance suite</td></tr>
                <tr><th>Says what is safe to delete</th><td class="ours">Yes, a verdict and a reason on every item</td><td>No per-item verdict; system files are protected and you judge the rest</td><td>Its listing says it trims outdated caches, broken downloads and logs</td></tr>
                <tr><th>Subscription</th><td class="ours">No</td><td>No</td><td>Yearly or monthly; a one-time purchase is also listed</td></tr>
              </tbody>
            </table>
          </div>
          <p class="source">Sources: <a href="{DAISYDISK_SITE}">daisydiskapp.com</a> and the US <a href="{CLEANMYMAC_STORE}">Mac App Store</a>, {COMPETITORS_CHECKED}.</p>
          <div class="guides">
            <a href="/storagejanitor-vs-daisydisk/">StorageJanitor vs DaisyDisk</a>
            <a href="/storagejanitor-vs-cleanmymac/">StorageJanitor vs CleanMyMac</a>
          </div>
        </div>
      </section>

      <section class="section" id="pricing">
        <div class="wrap">
          <div class="section-head">
            <h2>Free to scan. $9.99 once for everything.</h2>
            <p class="section-lead">Scanning is free, and so is removing up to 2 GB in total. One price unlocks the rest. No subscription and no account.</p>
          </div>
          {plans()}
          <div class="actions">{get_button()}<a class="button button-quiet" href="/pricing/">Free and paid, compared</a></div>
        </div>
      </section>

      <section class="section band">
        <div class="wrap faq-layout">
          <div class="faq-side">
            <h2>Questions.</h2>
            <div class="guides">
              {"".join(f'<a href="{href}">{name}</a>' for href, name, _ in GUIDES[:3])}
              <a href="/guides/">All guides</a>
            </div>
          </div>
          {faq_html(HOME_FAQ)}
        </div>
      </section>"""

page(
    "/",
    "StorageJanitor: see what's filling your Mac and free up what's safe",
    "A Mac app that explains what is using your disk, including System Data, says what is safe to delete, and removes only what you choose. Free to scan.",
    home_body,
    [APP_SCHEMA, faq_schema(HOME_FAQ)],
    ("See what's filling your Mac.", "Scanning is free. Nothing is removed until you've seen the list."),
)

# ── What is System Data ─────────────────────────────────────────────────
system_data_faq = [
    (
        "What is System Data on a Mac?",
        "System Data is the storage category macOS uses for everything it can't place in another category such as "
        "Applications, Documents or Photos. It is mostly app data, caches, logs, local snapshots and system files.",
    ),
    (
        "Is it safe to delete System Data?",
        "Parts of it. Caches, logs and files in the Trash are safe to remove because apps recreate them. App data, "
        "such as message history and app settings, is not. You can't delete System Data as a whole; you remove "
        "specific items inside it.",
    ),
    (
        "Why is System Data so large?",
        "Because it is a leftover figure, it grows with anything macOS doesn't classify: browser and app caches, "
        "chat app media, local Time Machine snapshots, and for developers, tools like Xcode and Docker.",
    ),
    (
        "Does restarting reduce System Data?",
        "Sometimes. A restart clears temporary files and swap space, which can free a few gigabytes. It doesn't "
        "remove caches or app data.",
    ),
    (
        "How do I see what is inside System Data?",
        "System Settings doesn't show it. You can inspect <code>~/Library</code> in Finder folder by folder, or use "
        "an app such as StorageJanitor that splits System Data into named parts and lists the largest items.",
    ),
]
system_data_content = f"""          <h2>Why macOS shows it as one block</h2>
          <p>Open <strong>System Settings → General → Storage</strong> and you'll see categories such as Applications, Documents and Photos, and then System Data. macOS works out the named categories first. System Data is what remains: used space that didn't fit anywhere else. Howard Oakley of The Eclectic Light Company describes it as a category of leftovers, not a real one (<a href="https://eclecticlight.co/2025/02/11/what-is-system-data-in-storage-settings/">source</a>). Apple calls it a general category, for the Apple and third-party files that fall outside the more specific ones (<a href="https://support.apple.com/en-us/102624">Free up storage space on Mac</a>).</p>
          <p>That is why the number can be 50 GB on one Mac and 200 GB on another, and why there is no button to open it.</p>

          <h2>What is usually inside</h2>
          <div class="table-scroll wide">
            <table>
              <thead><tr><th>Part</th><th>What it is</th><th>Where it lives</th></tr></thead>
              <tbody>
                <tr><th>App data</th><td>Settings, databases and downloaded content apps keep for you</td><td><span><code>~/Library/Application Support</code>, <code>~/Library/Containers</code></span></td></tr>
                <tr><th>App caches</th><td>Temporary files apps keep to work faster</td><td><code>~/Library/Caches</code></td></tr>
                <tr><th>Logs</th><td>Diagnostic records from apps and macOS</td><td><code>~/Library/Logs</code></td></tr>
                <tr><th>Local snapshots</th><td>Time Machine copies kept on the internal disk</td><td>Managed by macOS</td></tr>
                <tr><th>System files</th><td>Shared components, swap space and temporary files</td><td><span><code>/Library</code>, <code>/private/var</code></span></td></tr>
              </tbody>
            </table>
          </div>
          <p>On a developer's Mac the largest parts are often tools: Xcode build files and simulators, Docker disk images, and package manager caches for npm, Yarn or pip. See <a href="/free-up-space-mac-developers/">what is safe to delete on a developer's Mac</a>.</p>

          <h2>What is safe to delete, and what isn't</h2>
          <ul class="ledger verdicts wide">
            <li><span class="ledger-name">Browser caches<span class="ledger-why">Chrome, Safari and others download them again as you browse.</span></span><span class="verdict safe">Safe to delete</span></li>
            <li><span class="ledger-name">Logs<span class="ledger-why">Only useful when reporting a problem.</span></span><span class="verdict safe">Safe to delete</span></li>
            <li><span class="ledger-name">Files in the Trash<span class="ledger-why">Already deleted; emptying gives the space back.</span></span><span class="verdict safe">Safe to delete</span></li>
            <li><span class="ledger-name">Other app caches<span class="ledger-why">Most rebuild, but some hold downloads, such as offline music in Spotify.</span></span><span class="verdict review">Check first</span></li>
            <li><span class="ledger-name">Data left by deleted apps<span class="ledger-why">Usually unwanted, but check the app really is gone.</span></span><span class="verdict review">Check first</span></li>
            <li><span class="ledger-name">App data<span class="ledger-why">Message history, app settings and saved work live here.</span></span><span class="verdict keep">Keep</span></li>
            <li><span class="ledger-name">System files<span class="ledger-why">macOS manages these itself.</span></span><span class="verdict keep">Keep</span></li>
          </ul>
          <div class="callout"><p><strong>Don't delete folders from <code>~/Library</code> because they are large.</strong> Size says nothing about safety. Application Support holds things like your Messages history and app licenses.</p></div>

          <h2>How to clear System Data on Mac</h2>
          <ol class="steps">
            <li><strong>Restart your Mac.</strong> This clears temporary files and swap space.</li>
            <li><strong>Empty the Trash.</strong> Files in the Trash still use space.</li>
            <li><strong>Clear your browser's cache</strong> from the browser's own settings. <a href="/clear-cache-on-mac/">How, and which other caches are safe</a>.</li>
            <li><strong>Check local snapshots.</strong> In Terminal, <code>tmutil listlocalsnapshots /</code> lists them. macOS removes them on its own when space runs low, so only delete one by hand (<code>tmutil deletelocalsnapshots</code> followed by its date) if you need the space now. <a href="/time-machine-local-snapshots/">More on local snapshots</a>.</li>
            <li><strong>Remove data left by apps you've deleted.</strong> Look in <code>~/Library/Application Support</code> for folders named after apps you no longer have.</li>
          </ol>

          <h2>How StorageJanitor shows it</h2>
          <p>StorageJanitor scans the whole disk and draws one bar. The part macOS calls System Data is bracketed and split into app data, caches, system files and logs. Below it, the biggest items are listed with a plain name and a verdict.</p>
          <p>This figure is measured from the files themselves, so it won't match System Settings exactly. Developer tools, device backups and snapshots, which macOS also counts as System Data, are shown as their own categories.</p>
          <div class="wide">{window("space", "StorageJanitor's storage bar with System Data bracketed at 46.4 GB and split into named parts, above a list of the biggest items with verdicts")}</div>"""
article(
    "/what-is-system-data-on-mac/",
    "What is System Data on Mac, and what's safe to delete?",
    "System Data is everything macOS can't sort into another storage category: app data, caches, logs and snapshots. What's inside and what is safe to delete.",
    "What is System Data on Mac, and what's safe to delete?",
    "System Data is the storage category macOS uses for everything it can't sort into another category. It is mostly app data, caches, logs, local snapshots and system files. Caches, logs and the Trash are safe to delete. App data is not.",
    system_data_content,
    system_data_faq,
    "What is System Data on Mac?",
    ("See what's in your System Data", "One scan shows what each part is and which items are safe to remove. Nothing is removed until you've seen the list."),
    in_short=[
        "System Data is a leftover figure: the used space macOS couldn't put in any other category.",
        "It is mostly app data, caches, logs, local snapshots and system files.",
        "Caches, logs and the Trash are safe to delete. App data and system files are not.",
        "You can't delete System Data as a whole. You remove specific items inside it.",
    ],
)

# ── Mac storage full ────────────────────────────────────────────────────
full_faq = [
    (
        "What should I delete first when my Mac storage is full?",
        "Start with things you can't lose: empty the Trash, delete installers in Downloads, and clear browser "
        "caches. Then look at old iPhone backups, apps you no longer use, and large files you haven't opened in months.",
    ),
    (
        "Why is my Mac storage full when I have few files?",
        "The space is usually in places Finder doesn't show by default: app caches, app data, device backups and "
        "local snapshots, most of which macOS reports as System Data.",
    ),
    (
        "How much free space should a Mac have?",
        "There is no official figure. Keeping around 10% of the disk free leaves macOS room for updates, swap "
        "space and temporary files.",
    ),
    (
        "What is purgeable space?",
        "Purgeable space holds files macOS can remove on its own when room is needed, such as local snapshots and "
        "files also stored in iCloud. It already counts toward the space available to you.",
    ),
    (
        "Is it safe to use a Mac cleaner app?",
        "It depends on what the app removes. Prefer one that shows every item before removing it, explains why "
        "each is safe, and moves anything you might want to the Trash instead of deleting it.",
    ),
]
full_content = f"""          <h2>First, see where the space went</h2>
          <p>Open <strong>System Settings → General → Storage</strong>. The bar at the top shows your categories. If <strong>System Data</strong> is the largest, the space is in caches, app data and backups that macOS doesn't break down. <a href="/what-is-system-data-on-mac/">Here is what System Data contains</a>.</p>

          <h2>What to remove, in order of risk</h2>
          <h3>No risk</h3>
          <ol class="steps">
            <li><strong>Empty the Trash.</strong> Right-click the Trash in the Dock and choose Empty Trash.</li>
            <li><strong>Delete installers in Downloads.</strong> Files ending in <code>.dmg</code>, <code>.pkg</code> or <code>.zip</code> that you've already installed from.</li>
            <li><strong>Clear browser caches.</strong> In Chrome: Settings → Privacy and security → Delete browsing data → Cached images and files. Safari and Firefox have the same option. <a href="/clear-cache-on-mac/">More on clearing caches</a>.</li>
            <li><strong>Restart.</strong> This clears temporary files and swap space.</li>
          </ol>
          <h3>Check first</h3>
          <ol class="steps">
            <li><strong>Old iPhone and iPad backups.</strong> <a href="/delete-iphone-backups-on-mac/">In Finder</a>, select your device, then Manage Backups. A backup can be 10 GB or more. Keep it unless the device also backs up to iCloud.</li>
            <li><strong>Apps you no longer use.</strong> Drag them from Applications to the Trash. Their data stays behind in <code>~/Library</code>.</li>
            <li><strong>Large files you haven't opened in months.</strong> In Finder, search This Mac, add the File Size filter (under Other), and sort by size.</li>
            <li><strong>Offline downloads in apps.</strong> Music, podcasts and video apps keep downloads you may have forgotten. Remove them inside each app.</li>
          </ol>
          <h3>Leave alone</h3>
          <ul class="plain">
            <li><strong>Anything in <code>/System</code> or <code>/private</code>.</strong> macOS manages these.</li>
            <li><strong><code>~/Library/Application Support</code> as a whole.</strong> It holds app settings, message history and licenses.</li>
            <li><strong>Your Photos library</strong>, unless you've moved it to iCloud or an external drive on purpose.</li>
          </ul>
          <div class="callout note"><p><strong>If macOS says the disk is full but shows free space,</strong> some of that space is purgeable: macOS frees it when needed. Restarting can release some of it.</p></div>

          <h2>The quicker way</h2>
          <p>StorageJanitor does the steps above in one scan. It totals what is safe to delete right now, then lists the rest as suggestions: device backups, large old files, unused apps, installers and data left by deleted apps. Each has a size and a reason.</p>
          <div class="wide">{window("home", "StorageJanitor's home screen: 12.4 GB safe to delete right now, followed by suggestions with sizes", caption=FULL_VERSION_CAPTION)}</div>"""
article(
    "/mac-storage-full/",
    "Mac storage full? What to remove first, and what to leave",
    "When your Mac says storage is full: what is safe to remove first, what to check before deleting, and what to leave alone. Step by step.",
    "Mac storage full? What to remove first, and what to leave",
    "When a Mac's storage is full, start with what you can't lose: empty the Trash, delete used installers in Downloads and clear browser caches. Then check old iPhone backups, unused apps and large old files. Leave system folders and app data alone.",
    full_content,
    full_faq,
    "Mac storage full",
    ("Find out what's safe to remove", "Scan your whole disk and see the list before anything is removed. Items you might want back go to the Trash."),
    in_short=[
        "Start with what you can't lose: the Trash, used installers in Downloads, and browser caches.",
        "Then check old iPhone backups, apps you no longer use, and large files you haven't opened in months.",
        "Leave <code>/System</code>, <code>/private</code> and <code>~/Library/Application Support</code> alone.",
        "If System Data is the largest category, the space is in caches, app data and backups.",
    ],
)

# ── How to clear the cache ──────────────────────────────────────────────
APPLE_SAFARI_CACHE = "https://support.apple.com/guide/safari/manage-cookies-sfri11471/mac"
GOOGLE_CHROME_CACHE = "https://support.google.com/chrome/answer/2392709"
APPLE_FREE_UP = "https://support.apple.com/en-us/102624"
cache_by_hand = [
    ("Quit the app.", "An app that is open is still writing to its cache."),
    ("Open the Caches folder.", "In Finder, choose Go → Go to Folder and enter <code>~/Library/Caches</code>."),
    (
        "Open the folder named after the app.",
        "Many are named like <code>com.company.app</code>. Move what is inside it to the Trash, not the folder itself.",
    ),
    ("Empty the Trash.", "The space comes back when the Trash is emptied."),
]
cache_faq = [
    (
        "Is it safe to delete everything in ~/Library/Caches?",
        "Mostly, but not entirely. Most apps rebuild their cache, but a few keep downloads there, such as offline "
        "music in Spotify. Clear the folder of one app at a time, with that app closed, and don't delete the Caches "
        "folder itself.",
    ),
    (
        "Does clearing the cache delete my passwords or bookmarks?",
        "No. A browser stores bookmarks, passwords and history separately from its cache. Removing cookies and "
        "website data is a different step, and that one signs you out of websites.",
    ),
    (
        "Does clearing the cache make a Mac faster?",
        "No. It gives disk space back. Apps then rebuild what they need, so the first launch or page load afterwards "
        "can be slower.",
    ),
    (
        "Why does the cache come back after I clear it?",
        "Because apps rebuild it as you use them. A cache that returns is doing its job; it only needs clearing when "
        "you need the space or an app is misbehaving.",
    ),
    (
        "How do I clear the system cache on a Mac?",
        "You don't need to: macOS manages its own caches. Restarting clears temporary files, and Apple says starting "
        "in safe mode clears certain system caches.",
        f'See <a href="{APPLE_FREE_UP}">Apple\'s guide to freeing up storage</a>.',
    ),
]
cache_content = f"""          <h2>What a cache is</h2>
          <p>A cache is a copy an app keeps so it doesn't have to fetch or work out the same thing twice: the images on a web page, a package it downloaded, a file it built. The app can get all of it again, which is why caches are the first place to look when a disk is full.</p>
          <p>Caches are also a large part of what macOS reports as <a href="/what-is-system-data-on-mac/">System Data</a>.</p>

          <h2>Which caches are safe to delete</h2>
          {plain_verdicts([
              ("Browser caches", "Browsers download them again as you browse. Bookmarks, passwords and history are stored elsewhere.", "safe"),
              ("Other app caches", "Most rebuild, but a few hold downloads you'd miss, such as offline music.", "review"),
              ("Temporary files macOS manages", "macOS clears these itself.", "keep"),
          ])}
          <div class="callout"><p><strong>Don't delete a folder because it is large.</strong> <code>~/Library/Application Support</code> and <code>~/Library/Containers</code> sit next to Caches, and they hold app data: message history, settings and licenses. That is not cache, and it doesn't come back.</p></div>

          <h2>How to clear your browser's cache</h2>
          {steps([
              ("Safari.", f'Choose Safari → Settings, then click Privacy. Click Manage Website Data, then Remove All. This removes cookies too, so websites will ask you to sign in again (<a href="{APPLE_SAFARI_CACHE}">Apple\'s steps</a>).'),
              ("Chrome.", f'At the top right, select More, then Delete browsing data. Choose a time range, tick Cached images and files, and select Delete data. Leave cookies unticked to stay signed in (<a href="{GOOGLE_CHROME_CACHE}">Google\'s steps</a>).'),
              ("Firefox.", "Open Settings → Privacy &amp; Security and use the Clear Data button under Cookies and Site Data, with the cache option ticked."),
          ])}

          <h2>How to clear an app's cache by hand</h2>
          {steps(cache_by_hand)}

          <h2>Caches that are not worth deleting</h2>
          <ul class="plain">
            <li><strong>Caches that hold downloads.</strong> Spotify keeps offline music in its cache. Testing tools keep whole browsers in theirs, and AI tools keep models, which take a long time to download again.</li>
            <li><strong>System caches.</strong> <code>/Library/Caches</code> and the private cache folders under <code>/private/var/folders</code> belong to macOS and to every account on the Mac. Leave them to macOS.</li>
            <li><strong>Anything an open app is using.</strong> Quit the app first, or it rewrites the files as you remove them.</li>
          </ul>

          <h2>How StorageJanitor handles caches</h2>
          <p>StorageJanitor marks a cache Safe to delete only when it knows what is inside: the browser caches above, known developer caches, and the cache folders inside apps such as Slack and Discord. Every other cache is Check first, so it is moved to the Trash, not deleted.</p>
          <p>Before anything is removed you see the exact list, with each item's name, path and size. If it can see that the app owning a cache is open, that cache is skipped until you quit the app.</p>
          <div class="wide">{cut("sheet", "StorageJanitor's review sheet listing the caches that will be deleted: Safari, Slack, Discord, WhatsApp and Firefox, each with its path and size", 1238, 1342, phone="review")}</div>"""
article(
    "/clear-cache-on-mac/",
    "How to clear the cache on a Mac: what is safe to delete",
    "Browser caches are safe to clear. Most app caches rebuild, but a few hold downloads you'd miss. Which Mac caches to delete, which to leave, and how.",
    "How to clear the cache on a Mac, and which caches are safe to delete",
    "A Mac keeps browser caches, app caches in <code>~/Library/Caches</code>, and system caches that macOS manages itself. Browser caches are safe to clear: they rebuild as you browse. Most app caches rebuild too, but a few hold things you'd miss, such as offline music in Spotify. Leave system caches to macOS.",
    cache_content,
    cache_faq,
    "Clear the cache on a Mac",
    ("See which caches are safe on your Mac", "One scan lists every cache with its size and a verdict. Nothing is removed until you've seen the list."),
    in_short=[
        "Browser caches are safe to clear. Bookmarks, passwords and history are stored elsewhere.",
        "Most app caches rebuild themselves. A few hold downloads, such as offline music in Spotify, so check those first.",
        "Don't delete the whole <code>~/Library/Caches</code> folder, or anything in <code>~/Library/Application Support</code>: that is data, not cache.",
        "Clearing a cache frees disk space. It doesn't make a Mac faster.",
    ],
    how_to=("How to clear an app's cache on a Mac by hand", cache_by_hand),
)

# ── Time Machine local snapshots ────────────────────────────────────────
APPLE_SNAPSHOTS = "https://support.apple.com/en-us/102154"
snapshots_apple_way = [
    ("Open Time Machine settings.", "Choose Apple menu → System Settings, click General, then Time Machine."),
    ("Turn automatic backups off for a moment.", "Click Options and set the backup frequency to Manually, then click Done."),
    ("Wait a few minutes.", "macOS deletes the local snapshots."),
    ("Turn automatic backups back on.", "Set the backup frequency back to what it was."),
]
snapshots_faq = [
    (
        "Is it safe to delete local snapshots?",
        "Yes. They are extra copies kept on the Mac itself. Your files stay where they are, and the backups on your "
        "Time Machine disk are not touched. What you give up is restoring a version from the last day while the "
        "backup disk is not connected.",
    ),
    (
        "Do local snapshots use up my storage?",
        "They occupy space on the disk, but Apple says the Mac counts that space as available, and macOS deletes "
        "snapshots when the space is needed for something else.",
    ),
    (
        "How long does macOS keep a local snapshot?",
        "Apple says Time Machine saves a snapshot about every hour and keeps it for 24 hours. It also keeps a "
        "snapshot of the last successful backup until the space is needed.",
    ),
    (
        "How do I see the local snapshots on my Mac?",
        "Run <code>tmutil listlocalsnapshots /</code> in Terminal. After a heading line, each line is one snapshot, "
        "named with the date and time it was made. StorageJanitor shows how many there are on its first screen.",
    ),
    (
        "Does deleting local snapshots delete my Time Machine backups?",
        "No. Local snapshots live on the Mac's internal disk. Backups on an external Time Machine disk are separate "
        "and stay as they are.",
    ),
]
snapshots_content = f"""          <h2>What local snapshots are</h2>
          <p>Besides the backups on your backup disk, Time Machine keeps snapshots on the Mac's own disk, and uses them to restore files when the backup disk isn't available. Apple says it saves one about every hour and keeps each for 24 hours, keeps one more from the last successful backup until the space is needed, and saves another before a macOS update is installed (<a href="{APPLE_SNAPSHOTS}">About Time Machine local snapshots</a>).</p>
          <p>Apple also says macOS deletes snapshots on its own, as they age or as space is needed for other things, and that the Mac counts the space they use as available storage. That is why you rarely need to delete one yourself.</p>

          <h2>When deleting them makes sense</h2>
          <ul class="plain">
            <li><strong>You need the space now.</strong> A large download or an update can fail before macOS has thinned its snapshots.</li>
            <li><strong>The numbers don't add up.</strong> The disk looks fuller than your files explain, and the list of snapshots is long.</li>
          </ul>

          <h2>How to see the snapshots on your Mac</h2>
          <p>In Terminal:</p>
          <pre><code>tmutil listlocalsnapshots /</code></pre>
          <p>The first line is a heading. Each line after it is one snapshot, and its name carries the date and time it was made, such as <code>2026-10-01-194723</code>. If only the heading appears, there are none.</p>

          <h2>How to delete local snapshots</h2>
          <h3>Apple's way, in System Settings</h3>
          <p>These are Apple's steps for macOS Ventura 13 and later.</p>
          {steps(snapshots_apple_way)}
          <h3>In Terminal</h3>
          <p>To delete one snapshot, pass its date:</p>
          <pre><code>tmutil deletelocalsnapshots 2026-10-01-194723</code></pre>
          <p>To delete every local snapshot on the startup disk:</p>
          <pre><code>tmutil deletelocalsnapshots /</code></pre>
          <p>To ask macOS to give back a set amount instead, name the amount in bytes and an urgency from 1 to 4. This asks for 10 GB, at the highest urgency:</p>
          <pre><code>tmutil thinlocalsnapshots / 10000000000 4</code></pre>
          <div class="callout note"><p><strong>Some snapshots are not Time Machine's.</strong> macOS keeps snapshots of its own for system updates. These commands don't delete them, and only macOS removes them.</p></div>

          <h2>How StorageJanitor shows them</h2>
          <p>StorageJanitor's first screen says how many snapshots macOS is keeping on the disk, and explains what they are. The full version removes the Time Machine snapshots for you, one by one, and says what will happen before you confirm. Backups on a Time Machine disk are not touched, and the snapshots macOS keeps for its own updates are left to macOS.</p>
          <div class="wide">{window("home", "StorageJanitor's first screen, with a row saying macOS is keeping 6 backup snapshots on this disk and a Remove button", caption=FULL_VERSION_CAPTION)}</div>"""
article(
    "/time-machine-local-snapshots/",
    "Time Machine local snapshots on Mac: how to delete them",
    "Local snapshots are copies Time Machine keeps on your Mac's own disk. macOS removes them itself; here is when and how to delete them by hand.",
    "Time Machine local snapshots on Mac: what they are and how to delete them",
    "Local snapshots are copies of recently changed files that Time Machine keeps on your Mac's own disk. Apple says one is saved about every hour and kept for 24 hours, and that macOS deletes them as they age or when the space is needed. To delete them yourself, turn automatic backups off for a few minutes, or use <code>tmutil</code> in Terminal.",
    snapshots_content,
    snapshots_faq,
    "Time Machine local snapshots",
    ("See how many snapshots your Mac is keeping", "The first screen counts them and explains them. Scanning is free."),
    in_short=[
        "Local snapshots are extra copies kept on the Mac itself. Deleting them does not touch your files or your Time Machine backups.",
        "macOS removes them on its own: after 24 hours, or sooner when the space is needed.",
        "To remove them now, set Time Machine to back up manually for a few minutes, or run <code>tmutil deletelocalsnapshots /</code>.",
        "The snapshots macOS keeps for its own updates can only be removed by macOS.",
    ],
    how_to=("How to delete Time Machine local snapshots in System Settings", snapshots_apple_way),
)

# ── A developer's Mac ───────────────────────────────────────────────────
developer_faq = [
    (
        "Is it safe to delete Xcode's DerivedData?",
        "Yes. DerivedData holds build files, and Xcode recreates them on your next build. The first build afterwards "
        "is slower.",
    ),
    (
        "Is it safe to delete node_modules?",
        "Yes, if the project still has its package.json and lockfile: your package manager installs everything "
        "again. StorageJanitor marks node_modules Check first and moves it to the Trash, because reinstalling needs "
        "a connection and time.",
    ),
    (
        "How do I free up Docker disk space on a Mac?",
        "Run <code>docker system df</code> to see what is using it, then <code>docker system prune</code> to remove "
        "stopped containers, unused networks, dangling images and unused build cache. Don't delete Docker's folder in "
        "<code>~/Library/Containers</code>: that removes every container, every image and the data in your volumes.",
    ),
    (
        "Can I delete the ~/.npm folder?",
        "Delete the cache inside it, not the folder. <code>~/.npm/_cacache</code> holds packages npm downloaded "
        "before, and npm fetches them again the next time a project asks for them. <code>npm cache clean --force</code> does "
        "the same thing.",
    ),
    (
        "Is it safe to delete ~/.gradle or ~/.m2?",
        "Not without looking. The downloaded packages come back on the next build, but your Gradle and Maven "
        "settings are in those folders too. They can hold signing keys and repository passwords, and those do not "
        "come back.",
    ),
]
developer_content = f"""          <h2>Where the space goes</h2>
          <p>StorageJanitor started as this exact problem. On the Mac it was first built for, System Data showed 127 GB. The largest folders turned out to be Yarn's cache at 45 GB, npm's cache at 21 GB, Docker's disk at 19 GB, and the Puppeteer and uv caches at about 16 GB together. About 66 GB came back.</p>
          <p>macOS's storage screen names none of those folders. Most of that space was counted as <a href="/what-is-system-data-on-mac/">System Data</a>.</p>

          <h2>Safe to delete: the tool rebuilds it</h2>
          <p>These hold copies a tool can download or build again.</p>
          {plain_verdicts([
              ("Xcode build files", "Xcode recreates them on your next build.", "safe"),
              ("Package manager caches", "npm, Yarn, pip and uv download packages again when a project needs them.", "safe"),
              ("Homebrew downloads", "Kept only to reinstall faster.", "safe"),
          ])}
          <p>Most of these tools have a command of their own that does the same job:</p>
          <div class="table-scroll wide">
            <table>
              <thead><tr><th>Tool</th><th>Command</th><th>What it removes</th></tr></thead>
              <tbody>
                <tr><th>npm</th><td><code>npm cache clean --force</code></td><td>Every package in npm's cache</td></tr>
                <tr><th>Yarn</th><td><code>yarn cache clean</code></td><td>Every package in Yarn's cache</td></tr>
                <tr><th>pip</th><td><code>pip cache purge</code></td><td>Every package pip downloaded</td></tr>
                <tr><th>uv</th><td><code>uv cache clean</code></td><td>Every package in uv's cache</td></tr>
                <tr><th>Homebrew</th><td><code>brew cleanup</code></td><td>Old versions and outdated downloads</td></tr>
                <tr><th>Go</th><td><code>go clean -cache</code></td><td>The build cache</td></tr>
              </tbody>
            </table>
          </div>

          <h2>Check first: deleting the folder costs you something</h2>
          <p>These look like caches, and several are very large. Deleting the folder itself loses work, breaks a tool, or frees far less than its size suggests. Each has a safer way.</p>
          {plain_verdicts([
              ("Docker's disk", "Your containers, images and volumes live here.", "review"),
              ("Simulators and Xcode archives", "Remove them from inside Xcode.", "review"),
              ("AI models and test browsers", "They come back, but can take a long time to download.", "review"),
              ("Toolchains and IDE caches", "Removing them can break a tool or lose settings.", "review"),
          ])}

          <h2>Build folders inside your projects</h2>
          <p>Every project keeps its own copy of what it installed or built: <code>node_modules</code>, a Rust or Java <code>target</code> folder, a Python environment. Across many projects they add up, and old projects keep theirs forever.</p>
          <p>StorageJanitor finds them by their shape, wherever the project lives. Build output a tool recreates, such as Rust, Java and Swift build folders, is Safe to delete. <code>node_modules</code>, Python environments, CocoaPods and Terraform folders are Check first, so they are moved to the Trash.</p>

          <h2>See the size before you remove anything</h2>
          <p>To measure one folder in Terminal:</p>
          <pre><code>du -sh ~/Library/Developer/Xcode/DerivedData</code></pre>
          <p>To see what Docker is using:</p>
          <pre><code>docker system df</code></pre>
          <p>StorageJanitor measures all of these in one scan, lists them under Developer with their sizes, and shows the exact list before anything is removed.</p>
          <div class="wide">{window("space", "StorageJanitor's storage screen: the whole disk as one bar, with a list of the biggest items and a verdict on each")}</div>"""
article(
    "/free-up-space-mac-developers/",
    "Free up disk space on a developer's Mac: what is safe to delete",
    "Xcode build files, package caches, Docker, node_modules and AI models: which are safe to delete on a developer's Mac, and which only look like caches.",
    "Free up disk space on a developer's Mac",
    "On a developer's Mac the space usually goes to package caches, Xcode's build files and simulators, Docker's disk, build folders inside projects, and downloaded AI models. Package caches and Xcode's DerivedData are safe to delete: the tools download or rebuild them. Docker's disk, pnpm's store, and folders like <code>~/.gradle</code> and <code>~/.m2</code> are not: use each tool's own cleanup command.",
    developer_content,
    developer_faq,
    "A developer's Mac",
    ("Find the developer files filling your Mac", "One scan measures the caches, build folders and model stores, with a verdict on each. Scanning is free."),
    in_short=[
        "Safe to delete: Xcode's DerivedData, and the npm, Yarn, pip, uv and Homebrew caches. The tools rebuild them.",
        "Don't delete Docker's folder or pnpm's store. Use <code>docker system prune</code> and <code>pnpm store prune</code>.",
        "<code>~/.gradle</code> and <code>~/.m2</code> also hold settings that can contain passwords and signing keys. Those do not come back.",
        "Old projects keep their <code>node_modules</code> and build folders. Across many projects they add up.",
    ],
)

# ── vs DaisyDisk ────────────────────────────────────────────────────────
daisy_faq = [
    (
        "Is StorageJanitor a DaisyDisk alternative?",
        "Yes, for people who want to be told what is safe to remove. DaisyDisk maps your disk, protects system "
        "files and leaves the other decisions to you. StorageJanitor explains each large item and gives it a verdict.",
    ),
    (
        "Which is cheaper, DaisyDisk or StorageJanitor?",
        f"They cost the same: $9.99 as a one-time purchase, checked on {COMPETITORS_CHECKED}. DaisyDisk has a free "
        "trial and its license covers up to 5 personal Macs. StorageJanitor is free to scan and to remove up to "
        "2 GB in total.",
    ),
    (
        "Does DaisyDisk tell you what is safe to delete?",
        "Not per item. DaisyDisk's site says system files are automatically safeguarded and that only you decide "
        "what to delete; it links to a guide on identifying what is safe.",
    ),
    (
        "DaisyDisk vs CleanMyMac: which one?",
        "They do different jobs. DaisyDisk is a disk map for finding and deleting large files yourself, $9.99 "
        "once. CleanMyMac is an all-in-one suite that adds malware scanning and performance tools, sold by "
        "subscription or as a one-time purchase that covers one major version. If what you want is to be told what is safe to remove, "
        "StorageJanitor is a third option.",
    ),
    (
        "Does StorageJanitor have a disk map like DaisyDisk?",
        "It has a folder view with a treemap, but its main views are a storage bar by category and a list of the "
        "biggest items with explanations. DaisyDisk's sunburst map is the stronger tool for visual exploring.",
    ),
    (
        "Can StorageJanitor scan external drives?",
        "No. It scans the internal disk only. DaisyDisk scans external and network disks, and cloud storage.",
    ),
]
daisy_content = f"""          <h2>At a glance</h2>
          <div class="table-scroll wide">
            <table>
              <thead><tr><th></th><th>StorageJanitor</th><th>DaisyDisk</th></tr></thead>
              <tbody>
                <tr><th>Price</th><td class="ours">Free to scan; $9.99 once for everything</td><td>{DAISYDISK_PRICE}</td></tr>
                <tr><th>Main view</th><td class="ours">Storage bar by category and a list of the biggest items</td><td>Interactive sunburst map of the disk</td></tr>
                <tr><th>Says what is safe to delete</th><td class="ours">Yes: Safe to delete, Check first or Keep, with a reason</td><td>No per-item verdict; system files are protected and you judge the rest</td></tr>
                <tr><th>Breaks down System Data</th><td class="ours">Yes, into app data, caches, system files and logs</td><td>Reveals hidden space, System Data and snapshots for you to browse</td></tr>
                <tr><th>How removal works</th><td class="ours">Caches, logs and Trash contents are deleted; everything else goes to the Trash; a history is kept</td><td>You choose what to delete; files are deleted permanently</td></tr>
                <tr><th>Suggests unused apps, old backups, leftovers</th><td class="ours">Yes, as suggestions</td><td>No suggestions; you decide what to delete</td></tr>
                <tr><th>External, network and cloud disks</th><td>No</td><td class="ours">Yes</td></tr>
                <tr><th>Track record</th><td>New in 2026</td><td class="ours">Long established</td></tr>
              </tbody>
            </table>
          </div>
          <p class="source">DaisyDisk details from <a href="{DAISYDISK_SITE}">daisydiskapp.com</a>, checked {COMPETITORS_CHECKED}.</p>

          <h2>Where DaisyDisk is better</h2>
          <ul class="plain">
            <li><strong>Exploring visually.</strong> The sunburst map makes it quick to see which folder is large and to walk into it.</li>
            <li><strong>More disks.</strong> It scans external and network disks, and cloud storage. StorageJanitor only scans the internal disk.</li>
            <li><strong>A long track record.</strong> It has years of releases behind it.</li>
          </ul>

          <h2>Where StorageJanitor is better</h2>
          <ul class="plain">
            <li><strong>It answers "can I delete this?"</strong> Each item has a plain name, a verdict and a reason. You don't need to recognize a folder called <code>com.apple.MobileSync</code>.</li>
            <li><strong>It starts with an answer.</strong> The first screen is the amount that is safe to delete right now, with one button.</li>
            <li><strong>It guards the removal.</strong> Items marked Keep can't be selected {KEEP_EXCEPTION}, anything you might want goes to the Trash, files of apps it can see are open are skipped, and every removal is recorded.</li>
          </ul>
          <div class="wide">{window("space", "StorageJanitor listing the biggest items on a Mac, each with a plain name and a verdict")}</div>

          <h2>Which one to choose</h2>
          <p><strong>Choose DaisyDisk</strong> if you're comfortable judging folders yourself, want a fast visual map, or need to scan external drives.</p>
          <p><strong>Choose StorageJanitor</strong> if you want to know what is safe to remove without researching each folder, or if System Data is what's filling your disk.</p>"""
article(
    "/storagejanitor-vs-daisydisk/",
    "StorageJanitor vs DaisyDisk: which Mac storage app to choose",
    "DaisyDisk maps your disk; StorageJanitor explains each item and says what is safe to delete. Both are $9.99 once. An honest comparison.",
    "StorageJanitor vs DaisyDisk",
    "Both cost $9.99 once. DaisyDisk shows a visual map of your disk, protects system files and leaves the rest for you to judge. StorageJanitor explains each large item, gives it a verdict, and removes what you choose. DaisyDisk also scans external drives; StorageJanitor doesn't.",
    daisy_content,
    daisy_faq,
    "StorageJanitor vs DaisyDisk",
    ("See what's safe to delete on your Mac", "StorageJanitor explains each large item and removes only what you choose."),
)

# ── vs CleanMyMac ───────────────────────────────────────────────────────
cmm_faq = [
    (
        "Is StorageJanitor a CleanMyMac alternative?",
        "For freeing disk space, yes. StorageJanitor only handles storage. It has no malware scanner, performance "
        "tools or app updater, which CleanMyMac includes.",
    ),
    (
        "How much does CleanMyMac cost compared with StorageJanitor?",
        f"On the US Mac App Store on {COMPETITORS_CHECKED}, CleanMyMac had a 7-day free trial, then $39.99 a year "
        "or $9.99 a month, and $65.99 a year or $15.99 a month for Plus. StorageJanitor is free to scan and $9.99 once for the full version.",
    ),
    (
        "Is there a free CleanMyMac alternative?",
        "For seeing what is using your disk, yes. StorageJanitor is free to scan, explains every item, and removes "
        "up to 2 GB in total without paying. Beyond that it is $9.99 once. It does not replace CleanMyMac's "
        "malware or performance tools.",
    ),
    (
        "Is there a CleanMyMac alternative without a subscription?",
        "Yes. StorageJanitor is a one-time purchase at $9.99, and DaisyDisk is also $9.99 once. CleanMyMac sells a "
        "one-time purchase too; MacPaw says it covers updates for one major version.",
    ),
    (
        "Does StorageJanitor remove malware or speed up my Mac?",
        "No. It explains what is using your disk and removes what you choose. It makes no claims about speed or security.",
    ),
    (
        "How does StorageJanitor keep removal safe?",
        "It shows the full list before anything is removed. Only caches, logs and what is already in the Trash "
        "are deleted; everything else is moved to the Trash. Items marked Keep can't be selected "
        f"{KEEP_EXCEPTION}.",
    ),
]
cmm_content = f"""          <h2>At a glance</h2>
          <div class="table-scroll wide">
            <table>
              <thead><tr><th></th><th>StorageJanitor</th><th>CleanMyMac</th></tr></thead>
              <tbody>
                <tr><th>Price</th><td class="ours">Free to scan; $9.99 once for everything</td><td>7-day free trial, then $39.99 a year or $9.99 a month; Plus is $65.99 a year or $15.99 a month</td></tr>
                <tr><th>What it covers</th><td>Storage only</td><td class="ours">Cleanup, malware protection, performance, app updates and more</td></tr>
                <tr><th>Storage cleanup</th><td class="ours">A verdict and a reason on each item; caches, logs and Trash contents are deleted, everything else goes to the Trash; a history is kept</td><td>Its listing says it trims outdated caches, broken downloads, logs and email attachments, and finds duplicates and large old files</td></tr>
                <tr><th>Subscription</th><td class="ours">No subscription and no account</td><td>Yearly or monthly; a one-time purchase covers one major version</td></tr>
                <tr><th>Notarized by Apple</th><td>Not yet</td><td class="ours">Yes</td></tr>
              </tbody>
            </table>
          </div>
          <p class="source">CleanMyMac prices and features from the US <a href="{CLEANMYMAC_STORE}">Mac App Store</a> listing, checked {COMPETITORS_CHECKED}. MacPaw says a one-time purchase includes updates and fixes only for its current major version (<a href="https://macpaw.com/support/cleanmymac/knowledgebase/purchase-options">purchase options</a>).</p>

          <h2>Where CleanMyMac is better</h2>
          <ul class="plain">
            <li><strong>It does much more.</strong> Malware scanning, performance monitors, an app uninstaller and updater, and duplicate finding are part of one app.</li>
            <li><strong>It is established.</strong> It is notarized by Apple and sold on the Mac App Store, and its listing cites more than 16 years of experience.</li>
          </ul>

          <h2>Where StorageJanitor is better</h2>
          <ul class="plain">
            <li><strong>One price, once.</strong> $9.99 with no subscription to cancel.</li>
            <li><strong>It explains before it removes.</strong> You see what each item is and why it is or isn't safe.</li>
            <li><strong>It is conservative.</strong> Only caches, logs and what is already in the Trash are deleted. Everything else goes to the Trash, and items marked Keep can't be selected {KEEP_EXCEPTION}.</li>
            <li><strong>It does one job.</strong> No malware scanner and no menu-bar monitor. Nothing runs in the background unless you turn on the low-disk warning.</li>
          </ul>
          <div class="wide">{window("review", "StorageJanitor's review sheet listing every item that will be removed before anything happens")}</div>

          <h2>Which one to choose</h2>
          <p><strong>Choose CleanMyMac</strong> if you want one app for cleanup, malware checks and maintenance, and you're fine with its price.</p>
          <p><strong>Choose StorageJanitor</strong> if your problem is a full disk, you want to understand what is using it, and you'd rather pay once.</p>"""
article(
    "/storagejanitor-vs-cleanmymac/",
    "StorageJanitor vs CleanMyMac: a one-time-price alternative",
    "CleanMyMac is an all-in-one Mac suite. StorageJanitor only handles storage, explains each item, and costs $9.99 once. An honest comparison.",
    "StorageJanitor vs CleanMyMac",
    "CleanMyMac is an all-in-one suite for cleanup, malware protection and performance, sold by subscription (from $39.99 a year or $9.99 a month) or as a one-time purchase for one major version. StorageJanitor does one thing: it explains what is using your disk and removes what you choose, for $9.99 once. If you only need disk space back, StorageJanitor costs less; if you want a full maintenance suite, CleanMyMac covers more.",
    cmm_content,
    cmm_faq,
    "StorageJanitor vs CleanMyMac",
    ("See what is using your disk, free", "Scanning costs nothing. If you want everything it can do, it is $9.99 once, with no subscription."),
)

# ── Pricing ─────────────────────────────────────────────────────────────
pricing_faq = [
    ("How much does StorageJanitor cost?", "It is free to scan and to remove up to 2 GB in total. The full version is $9.99, paid once."),
    (
        "Does the 2 GB reset?",
        "No. It is a one-time allowance across everything you remove, including items moved to the Trash. An item "
        "bigger than what is left is skipped. Reinstalling the app, or deleting its history, doesn't bring it back.",
    ),
    ("Is there a subscription?", "No. There is no subscription and no account."),
    (
        "Is StorageJanitor free?",
        "Partly. The free version scans your whole disk, explains every item, and removes up to 2 GB in total, "
        "including uninstalling apps. Everything beyond that is in the full version, $9.99 paid once.",
    ),
    (
        "What does the full version add?",
        "Removal with no limit; fixes for local Time Machine snapshots and an oversized Spotlight index; every "
        "suggestion list (unused apps, old backups, large old files, leftovers, developer files); the list of "
        "what grew since an earlier scan (a day or more ago); and an optional low-disk warning.",
    ),
    ("Do I get updates?", "Yes. The app checks for updates and installs them from inside the app."),
    (
        "Which Macs does it run on?",
        "Macs with Apple Silicon (M1 and later). It scans the internal disk.",
    ),
    ("Can I buy it now?", "Not yet. StorageJanitor isn't on sale or available to download yet. These are the prices it will have at launch."),
]
pricing_body = f"""      <section class="page-head stage">
        <div class="wrap">
          <h1>Free to scan. $9.99 once for everything.</h1>
          <p class="answer">StorageJanitor is free to scan and to remove up to 2 GB in total. The full version is $9.99, paid once, with no subscription and no account.</p>
          <div class="actions">{get_button()}<a class="button button-quiet" href="/">See how it works</a></div>
          <p class="caveat">For Apple Silicon Macs. Coming soon: not available to download yet. Prices are what it will cost at launch.</p>
        </div>
      </section>
      <section class="section">
        <div class="wrap">
          <div class="section-head">
            <h2>What each version includes.</h2>
            <p class="section-lead">Start with the free version. It becomes the full version when you enter a license key.</p>
          </div>
          {plans()}
        </div>
      </section>
      <section class="section band">
        <div class="wrap">
          <div class="section-head">
            <h2>Free and full, side by side.</h2>
          </div>
          <div class="table-scroll">
            <table>
              <thead><tr><th></th><th>Free</th><th>Full version</th></tr></thead>
              <tbody>
                <tr><th>Scan the whole disk, with the System Data breakdown</th><td>Yes</td><td class="ours">Yes</td></tr>
                <tr><th>A verdict and a reason on every item</th><td>Yes</td><td class="ours">Yes</td></tr>
                <tr><th>Removing items, and uninstalling apps with their data (apps installed by the App Store are removed in Finder)</th><td>Up to 2 GB in total, one time</td><td class="ours">No limit</td></tr>
                <tr><th>Local snapshots and an oversized Spotlight index</th><td>Shown and explained</td><td class="ours">Fixed for you (the Spotlight rebuild asks for your password)</td></tr>
                <tr><th>Suggestion lists: unused apps, old backups, large old files, leftovers, developer files</th><td>Sizes shown; Trash and installer lists open</td><td class="ours">Open and act on them</td></tr>
                <tr><th>What grew since an earlier scan (a day or more ago)</th><td>The total</td><td class="ours">The full list</td></tr>
                <tr><th>Low-disk warning (hourly check, optional)</th><td>No</td><td class="ours">Yes</td></tr>
              </tbody>
            </table>
          </div>
        </div>
      </section>
      <section class="section">
        <div class="wrap">
          <div class="section-head">
            <h2>What similar apps cost.</h2>
            <p class="section-lead">Prices as listed on {COMPETITORS_CHECKED}.</p>
          </div>
          <div class="table-scroll">
            <table>
              <thead><tr><th>App</th><th>Price</th><th>What it is</th></tr></thead>
              <tbody>
                <tr><th>StorageJanitor</th><td class="ours">Free to scan; $9.99 once for everything</td><td>Storage explainer with safe removal</td></tr>
                <tr><th>DaisyDisk</th><td>{DAISYDISK_PRICE}</td><td>Visual disk map</td></tr>
                <tr><th>CleanMyMac</th><td>{CLEANMYMAC_PRICE}</td><td>All-in-one cleaning and maintenance suite</td></tr>
              </tbody>
            </table>
          </div>
          <p class="source">Sources: <a href="{DAISYDISK_SITE}">daisydiskapp.com</a> and the US <a href="{CLEANMYMAC_STORE}">Mac App Store</a>, {COMPETITORS_CHECKED}.</p>
          <div class="guides">
            <a href="/storagejanitor-vs-daisydisk/">StorageJanitor vs DaisyDisk</a>
            <a href="/storagejanitor-vs-cleanmymac/">StorageJanitor vs CleanMyMac</a>
          </div>
        </div>
      </section>
      <section class="section band">
        <div class="wrap faq-layout">
          <div class="faq-side">
            <h2>Questions.</h2>
          </div>
          {faq_html(pricing_faq)}
        </div>
      </section>"""
page(
    "/pricing/",
    "StorageJanitor pricing: free to scan, $9.99 once for everything",
    "StorageJanitor is free to scan and to remove up to 2 GB. The full version is $9.99 once, no subscription. See what each includes.",
    pricing_body,
    [APP_SCHEMA, faq_schema(pricing_faq)],
    ("Free to scan at launch.", "See what is using your disk before you decide about anything. The full version is $9.99 once.", ("/", "See how it works")),
    current="/pricing/",
)

# ── Guides added 2026-11-01 ──────────────────────────────────────────────
APPLE_MEMORY_USAGE = "https://support.apple.com/guide/activity-monitor/view-memory-usage-actmntr1004/mac"
APPLE_MORE_RAM = "https://support.apple.com/guide/activity-monitor/check-if-your-mac-needs-more-ram-actmntr34865/mac"
APPLE_FORCE_QUIT = "https://support.apple.com/102586"
memory_steps = [
    ("Save what you can.", "If an app still responds, save your work there first. Force quitting loses anything unsaved."),
    ("Quit what you don't need.", f'Press Option, Command and Esc together, select an app in the window that opens, and click Force Quit (<a href="{APPLE_FORCE_QUIT}">Apple\'s steps</a>). Start with the app you were not using.'),
    ("Find what is using the memory.", f'Open Activity Monitor from Applications → Utilities, click Memory, and sort by the Memory column. The graph at the bottom shows memory pressure (<a href="{APPLE_MEMORY_USAGE}">what each figure means</a>).'),
    ("Restart if it keeps happening.", "Choose Apple menu → Restart. If the Mac won't respond at all, Apple says to hold the power button for up to 10 seconds until it turns off."),
]
memory_content = f"""          <h2>What the message means</h2>
          <p>Apps have asked for more memory than macOS can give them. When RAM runs short, macOS compresses what it can and moves the rest to files on your disk, called swap. This message appears when that is no longer enough, and macOS asks you to quit something before the Mac stops responding.</p>
          <p>Apple describes the parts in its Activity Monitor guide: <em>Swap Used</em> is space on your startup disk, <em>Compressed</em> is memory squeezed to make room, and <em>Wired Memory</em> has to stay in RAM. We found no Apple page that explains this message itself, so the explanation here comes from those definitions.</p>

          <h2>What to do right now</h2>
          {{steps(memory_steps)}}

          <h2>How to read memory pressure</h2>
          <p>Look at memory pressure, not at how much memory is used. A Mac using nearly all of its RAM can be working normally. Apple says free memory doesn't necessarily mean better performance.</p>
          {{plain_verdicts_colors}}
          <p>Apple's meanings for each colour are on <a href="{APPLE_MORE_RAM}">its page about whether a Mac needs more RAM</a>.</p>

          <h2>Common causes</h2>
          <ul class="plain">
            <li><strong>A browser with many tabs.</strong> A single heavy tab can take gigabytes, and browsers often run each tab as its own process. In Chrome, choose Window → Task Manager to see which tab it is.</li>
            <li><strong>Video, audio and AI tools.</strong> Rendering, voice generation and local AI models hold large amounts of memory while they run, and a loaded model can stay in memory when idle.</li>
            <li><strong>A nearly full disk.</strong> Swap lives on your startup disk, so when the disk is nearly full there is less room for it. <a href="/mac-storage-full/">Free up some space</a> if yours is.</li>
            <li><strong>An app with a leak.</strong> If one app keeps growing while you do nothing in it, quit and reopen it, and check for an update.</li>
          </ul>

          <h2>What doesn't help</h2>
          <p>"Memory cleaner" apps force macOS to drop what it is holding, and it then has to load the same things back. Quitting the app that is using the memory is what gives it back.</p>

          <h2>Catching it next time</h2>
          <p>This message often arrives late, and macOS keeps little record of what led up to a freeze. StorageJanitor, when it is released, has an optional memory watch: it checks every few seconds, warns you when an app grows fast or memory runs low, and shows what was growing before a restart. It never quits anything by itself. You can <a href="/demo/">try the Memory screen in the demo</a>.</p>"""
memory_faq = [
    ("Does this message mean my Mac needs more RAM?", "Not necessarily. If it happens once, one app probably used too much. If memory pressure is yellow or red during your normal work, Apple says the Mac might need more RAM. Most current Macs can't be upgraded later, so check before you plan on it."),
    ("Will force quitting lose my work?", "Anything unsaved in that app can be lost. Save first if the app still responds, and start with apps you weren't using."),
    ("Which app should I quit first?", "The one using the most that you don't need right now. Activity Monitor's Memory column lists them, and the app you are working in may not be the largest."),
    ("Can a full disk cause this message?", "It can contribute. Swap is stored on your startup disk, so a nearly full disk leaves less room for it."),
]
article(
    "/mac-run-out-of-application-memory/",
    "Your system has run out of application memory: what to do",
    "When a Mac says it has run out of application memory: what the message means, what to do right now, and how to find the app using the memory.",
    "Your system has run out of application memory: what to do on a Mac",
    "This message means apps need more memory than macOS can give them. Save your work, then quit the apps you don't need: press Option, Command and Esc to open the Force Quit window. Activity Monitor's Memory tab shows which app is using the most.",
    memory_content.replace("{steps(memory_steps)}", steps(memory_steps)).replace("{plain_verdicts_colors}", '<ul class="plain"><li><strong>Green:</strong> the Mac is using its RAM efficiently.</li><li><strong>Yellow:</strong> it might eventually need more RAM.</li><li><strong>Red:</strong> it needs more RAM now. Quit something.</li></ul>'),
    memory_faq,
    "Run out of application memory",
    ("See what is using your Mac", "StorageJanitor shows what is using memory and disk, and warns you before either runs out."),
    in_short=[
        "It means apps want more memory than macOS can provide, even after compressing and swapping.",
        "Save your work, then quit what you don't need. Option, Command and Esc opens Force Quit.",
        "Activity Monitor's Memory tab shows which app is using the most.",
        "Judge by memory pressure, not by memory used. Memory cleaner apps don't fix this.",
    ],
    how_to=("What to do when a Mac runs out of application memory", memory_steps),
)

APPLE_BACKUPS = "https://support.apple.com/108809"
backup_steps = [
    ("Connect the device.", "Open Finder and connect your iPhone or iPad with a USB cable. If you're asked, tap Trust on the device and enter your passcode."),
    ("Open its backups.", "Select the device in Finder's sidebar, click the General tab, then click Manage Backups."),
    ("Delete the one you don't need.", "Right-click the backup and choose Delete. Apple's menu also offers Archive and Show In Finder."),
    ("Finish.", "Click OK when you're done."),
]
backups_content = f"""          <h2>Before you delete one</h2>
          <p>Apple is plain about this: after you delete a backup, you can't recover it. A local backup is only worth deleting if you won't need to restore from it.</p>
          <ul class="plain">
            <li><strong>Check you have a newer copy.</strong> A newer backup of the same device, or a recent iCloud backup, means the old one is safe to lose.</li>
            <li><strong>Old devices deserve a second look.</strong> A backup of a phone you no longer have may be the only copy of what was on it.</li>
            <li><strong>Want to keep one for good?</strong> Choose Archive. Apple says an archived backup won't be replaced by later backups.</li>
          </ul>

          <h2>How to delete a backup in Finder</h2>
          {{steps(backup_steps)}}
          <p>These are <a href="{APPLE_BACKUPS}">Apple's steps</a>. Deleting a backup from your Mac doesn't change anything on the iPhone itself.</p>

          <h2>Where backups are stored</h2>
          <p>Apple gives the folder as <code>~/Library/Application Support/MobileSync/Backup/</code>. To open it, choose Go → Go to Folder in Finder and paste that in. Each backup is one folder with a long name made of letters and numbers, which is why Manage Backups is easier: it shows the device name and the date.</p>
          <p>If you remove a backup by dragging it to the Trash, the space only comes back when you empty the Trash.</p>

          <h2>iCloud backups are separate</h2>
          <p>Backups on your Mac and backups in iCloud are different things. Deleting one on your Mac doesn't touch iCloud, and it doesn't give you any iCloud storage back. Those are managed in your iCloud settings.</p>

          <h2>How StorageJanitor handles backups</h2>
          <p>It lists each backup with its size and marks it Check first, because you can't get one back once it is really gone. Removing one moves it to the Trash, so you can still change your mind until you empty it.</p>"""
backups_faq = [
    ("Will deleting a backup delete anything on my iPhone?", "No. A backup on your Mac is a copy. Deleting it doesn't change what is on the phone."),
    ("Can I get a deleted backup back?", "Not after it has really been deleted. Apple says you can't recover it."),
    ("How big is an iPhone backup?", "It depends on what is on the phone, and it can run to many gigabytes. For an exact figure, choose Show In Finder from the backup's menu, select the folder, and choose File → Get Info."),
    ("Why is my backup not listed in Finder?", "Finder only lists backups made on this Mac in its backups folder. iCloud backups appear in your iCloud settings instead."),
]
article(
    "/delete-iphone-backups-on-mac/",
    "How to delete old iPhone backups on a Mac",
    "iPhone and iPad backups can take many gigabytes on a Mac. How to find and delete them in Finder, and what to check first, because they can't be recovered.",
    "How to delete old iPhone and iPad backups on a Mac",
    "To delete an iPhone or iPad backup on a Mac, connect the device, select it in Finder, click General, then Manage Backups. Right-click the backup and choose Delete. Check you have a newer copy first: Apple says a deleted backup can't be recovered.",
    backups_content.replace("{steps(backup_steps)}", steps(backup_steps)),
    backups_faq,
    "Delete iPhone backups",
    ("See how much your backups take", "StorageJanitor lists each backup with its size. Nothing is removed until you've seen the list."),
    in_short=[
        "In Finder, select the device, click General, then Manage Backups, then right-click a backup and choose Delete.",
        "A deleted backup can't be recovered, so make sure you have a newer copy first.",
        "Backups are kept in <code>~/Library/Application Support/MobileSync/Backup/</code>.",
        "iCloud backups are separate, and deleting one on your Mac doesn't touch them.",
    ],
    how_to=("How to delete an iPhone backup on a Mac", backup_steps),
)

APPLE_PHOTOS_OPTIMIZE = "https://support.apple.com/guide/photos/optimize-storage-in-photos-on-mac-phta9b4673b4/mac"
APPLE_PHOTOS_DELETE = "https://support.apple.com/guide/photos/delete-photos-videos-recover-deleted-pht3bfab2f96/mac"
APPLE_ICLOUD_PHOTOS = "https://support.apple.com/en-us/108782"
APPLE_MESSAGES_DELETE = "https://support.apple.com/guide/messages/delete-messages-and-conversations-icht1035/mac"
APPLE_MESSAGES_SETTINGS = "https://support.apple.com/guide/messages/change-general-settings-in-messages-on-mac-icht20001/mac"
media_content = f"""          <h2>Photos: keep originals in iCloud</h2>
          <p>If you use iCloud Photos, this is the option that frees the most without deleting anything. In Photos, choose Settings, click iCloud, turn on iCloud Photos and select Optimize Mac Storage. Apple says your Mac then keeps smaller versions when space is limited, and the full-size originals stay in iCloud (<a href="{APPLE_PHOTOS_OPTIMIZE}">Apple's steps</a>).</p>
          <p>It only helps if your iCloud plan has room for your whole library. Originals also have to finish uploading before the space can come back.</p>

          <h2>Photos: delete what you don't want</h2>
          <p>Deleting a photo doesn't free its space straight away. It moves to the Recently Deleted album, and Apple says items there are permanently deleted after 30 days. You can remove them from that album sooner (<a href="{APPLE_PHOTOS_DELETE}">Apple's steps</a>).</p>
          <div class="callout"><p><strong>With iCloud Photos on, a deletion happens everywhere.</strong> <a href="{APPLE_ICLOUD_PHOTOS}">Apple says</a> deleting a photo on one device removes it from every device using iCloud Photos.</p></div>
          <p>Long videos are usually the quickest win, because one can take as much space as thousands of photos.</p>

          <h2>Don't delete the library file</h2>
          <p>Your photos live in a single file in the Pictures folder, called Photos Library. It can be the largest item on your Mac, but deleting it deletes your library. Make it smaller from inside the Photos app.</p>

          <h2>Messages: keep them for less time</h2>
          <p>Messages keeps conversations and attachments forever unless you change it. In Messages, choose Settings, click General, and use the Keep messages menu. Apple says any option other than Forever removes older conversations automatically, with all their attachments (<a href="{APPLE_MESSAGES_SETTINGS}">Apple's page</a>).</p>
          <p>That is permanent housekeeping, so check for anything you want to keep before choosing a shorter period.</p>

          <h2>Messages: remove large attachments</h2>
          <p>System Settings → General → Storage lists recommendations and what each category is using, and it is the first place to look. You can also delete conversations in Messages, and they stay in Recently Deleted for up to 30 days.</p>
          <div class="callout"><p><strong>With Messages in iCloud on, deleting a conversation on your Mac removes it from your other devices too</strong> (<a href="{APPLE_MESSAGES_DELETE}">Apple's page</a>).</p></div>

          <h2>How StorageJanitor handles these</h2>
          <p>It marks your Photos library and Messages as Keep, so it never removes them, and it says how to shrink each one yourself. It shows how big they are next to everything else on your disk, so you can decide whether they are the place to start.</p>"""
media_faq = [
    ("Is it safe to delete the Messages attachments folder in Finder?", "We wouldn't. Messages keeps track of those files, so use the app or System Settings, which keep it consistent."),
    ("Why is Photos still large after I deleted photos?", "Deleted items stay in Recently Deleted for 30 days unless you remove them from that album sooner, and they use space until then."),
    ("Does Optimize Mac Storage delete my photos?", "No. Apple says full-size originals stay in iCloud and your Mac keeps smaller versions. You need enough iCloud storage for the whole library."),
    ("Will these steps free space immediately?", "Not always. Recently Deleted holds items back, and macOS can take time to hand space back after iCloud finishes uploading."),
]
article(
    "/photos-messages-storage-mac/",
    "Photos and Messages taking up space on a Mac: what to do",
    "Photos and Messages are often the largest things on a Mac. How to make them smaller with Optimize Mac Storage and Keep messages, without losing what matters.",
    "Photos and Messages taking up space on a Mac: how to shrink them",
    "To shrink Photos, turn on Optimize Mac Storage in Photos' iCloud settings, or delete large videos and empty Recently Deleted. To shrink Messages, shorten Keep messages in its General settings. With iCloud on, deleting on your Mac also deletes on your other devices.",
    media_content,
    media_faq,
    "Photos and Messages",
    ("See how much they really take", "StorageJanitor shows Photos and Messages next to everything else on your disk, and never removes them."),
    in_short=[
        "Optimize Mac Storage keeps originals in iCloud and smaller copies on your Mac.",
        "Deleted photos stay in Recently Deleted for 30 days unless you remove them sooner.",
        "Keep messages controls how long conversations and their attachments stay.",
        "With iCloud on, deleting on your Mac deletes on your other devices too. Never delete the Photos Library file itself.",
    ],
)

# ── What it touches, and what it never touches ─────────────────────
touches_faq = [
    (
        "What will StorageJanitor delete?",
        "Only items you select. Items marked Safe to delete are deleted: apps rebuild them, or they were already "
        "in the Trash. Items marked Check first are moved to the Trash. Items marked Keep can't be selected "
        f"{KEEP_EXCEPTION}.",
    ),
    (
        "What happens to a folder it doesn't recognize?",
        "It is shown with its size and treated as Keep. Nothing is offered for removal unless the app knows what it is.",
    ),
    (
        "Does it delete system files?",
        "Not as files. Removal only works inside your home folder and the Applications folder, and never on "
        "files owned by macOS. The full version has two separate fixes that ask macOS to do the work: removing "
        "local Time Machine snapshots and rebuilding the Spotlight index. Each says what will happen before you confirm.",
    ),
]
touches_content = f"""          <h2>How it decides</h2>
          <p>Every item gets one of three verdicts. Anything the app doesn't recognize is treated as Keep.</p>
          {plain_verdicts([
              ("Things that rebuild themselves", "Browser and tool caches, logs, build files, and what is already in the Trash.", "safe"),
              ("Things you might want", "Downloads, device backups, apps you don't use, and data left by deleted apps. They go to the Trash, so you can get them back.", "review"),
              ("Your files, and what macOS needs", "Documents, photos, messages, app data and system files.", "keep"),
          ])}
          <div class="callout note"><p><strong>What removal never does:</strong> remove anything you didn't select, remove files outside your home folder and Applications, follow a link out of your home folder, or remove files of an app it can see is open. Items marked Keep can't be selected {KEEP_EXCEPTION}.</p></div>"""
article(
    "/what-it-touches/",
    "What StorageJanitor touches, and what it never touches",
    "What StorageJanitor removes and what it leaves alone: three verdicts, Safe to delete, Check first and Keep, explained in plain words.",
    "What StorageJanitor touches, and what it never touches",
    "StorageJanitor only offers to remove what it recognizes. Everything else is shown with its size and left alone.",
    touches_content,
    touches_faq,
    "What it touches",
    ("See how it treats your Mac", "Scanning is free. Nothing is removed until you have seen the list."),
)

# ── Guides: the way in to every reading page ────────────────────────────
def hub_list(entries):
    return '<ul class="hub">' + "".join(f'<li><a href="{href}"><b>{name}</b><span>{summary}</span></a></li>' for href, name, summary in entries) + "</ul>"


guides_body = f"""      <section class="page-head stage">
        <div class="wrap">
          <nav class="crumbs" aria-label="Breadcrumb"><a href="/">StorageJanitor</a><span aria-current="page">Guides</span></nav>
          <h1>Guides to Mac storage</h1>
          <p class="answer">Plain answers to what a full Mac makes you ask: what System Data is, what is safe to delete, and what to leave alone. Each guide opens with the answer and works without the app.</p>
        </div>
      </section>
      <section class="section">
        <div class="wrap">
          <div class="section-head">
            <h2>Understand your disk.</h2>
            <p class="section-lead">What is using the space, why macOS doesn't say, and what to remove first.</p>
          </div>
          {hub_list(GUIDES)}
        </div>
      </section>
      <section class="section band">
        <div class="wrap">
          <div class="section-head">
            <h2>Compare the apps.</h2>
            <p class="section-lead">Where StorageJanitor is the better choice, and where the other app is.</p>
          </div>
          {hub_list(COMPARISONS + [("/what-it-touches/", "What StorageJanitor touches, and what it never touches", "What it removes and what it leaves alone, in plain words."), ("/pricing/", "Pricing", "Free to scan; $9.99 once for the full version.")])}
        </div>
      </section>"""
page(
    "/guides/",
    "Mac storage guides: System Data, caches, snapshots and more",
    "Plain guides to Mac storage: what System Data is, which caches are safe to delete, local snapshots, and what to remove first when the disk is full.",
    guides_body,
    [
        breadcrumbs("/guides/", "Guides"),
        {
            "@type": "ItemList",
            "name": "Guides to Mac storage",
            "itemListElement": [
                {"@type": "ListItem", "position": position, "name": name, "url": BASE + href}
                for position, (href, name, _) in enumerate(GUIDES + COMPARISONS, 1)
            ],
        },
    ],
    ("See what's filling your Mac.", "Scanning is free. Nothing is removed until you've seen the list.", ("/", "See how it works")),
    current="/guides/",
)

# ── About ───────────────────────────────────────────────────────────────
about_content = f"""          <h2>What it does about it</h2>
          <p>{ONE_LINE}</p>
          <p>It is not a "cleaner" suite. It has no malware scanner and no performance tools, and it makes no claims about speed.</p>

          <h2>Who it is for</h2>
          <p>Anyone whose Mac is full. On most Macs the space is in your own things: photos, messages, device backups, downloads and apps. The app says what each one is and how to make it smaller, and never removes them for you.</p>
          <p>It is for developers as much. On a developer's Mac the space is in what the tools keep: build files, package caches, containers and models. <a href="/free-up-space-mac-developers/">The app knows which rebuild themselves</a> and which only look like caches.</p>

          <h2>The rules it works by</h2>
          <ul class="plain">
            <li><strong>Explain before offering to remove.</strong> Every size comes with what the item is and why it is or isn't safe.</li>
            <li><strong>Delete only what rebuilds itself.</strong> Caches, logs and build files are deleted. Anything you might want is moved to the Trash.</li>
            <li><strong>The totals add up.</strong> Space the app couldn't read is shown as not checked, not hidden.</li>
            <li><strong>Nothing happens unseen.</strong> You get the exact list before a removal, and a history of every removal afterwards.</li>
          </ul>
          <p><a href="/what-it-touches/">What it touches, and what it never touches</a>, in plain words.</p>

          <h2>What removal checks first</h2>
          <p>Before any item is removed, the app checks five things. One failed check and the item is skipped.</p>
          {steps([
              ("The verdict allows it.", f"An item marked Keep is never removed {KEEP_EXCEPTION}, and one marked Check first only goes to the Trash."),
              ("It is inside your home folder or Applications.", "Nothing else on the disk can be removed."),
              ("It doesn't lead somewhere else.", "A link that points out of your home folder is refused."),
              ("It belongs to you.", "Files owned by the administrator account, such as apps from the App Store, are left for Finder."),
              ("Its app isn't open.", "If the app can see that the owning app is running, the item waits until you quit it."),
          ])}

          <h2>What stays on your Mac</h2>
          <p>Everything. There is no account and no telemetry, and the only network request is the check for app updates. The sizes from your last few scans are kept on your Mac, so it can show what grew.</p>

          <h2>What it can't do yet</h2>
          <ul class="plain">
            <li>It runs on Macs with Apple Silicon (M1 and later) only.</li>
            <li>It scans the internal disk. External drives aren't supported.</li>
            <li>It isn't available to download yet.</li>
          </ul>

          <h2>Who makes it</h2>
          <p>StorageJanitor is a solo project, made by one developer. It is free to scan, and <a href="/pricing/">$9.99 once</a> for the full version.</p>"""
article(
    "/about/",
    "About StorageJanitor: why it exists and how it works",
    "StorageJanitor began with one full Mac and 127 GB of unexplained System Data. Why it exists, the rules it works by, and what it checks before removing.",
    "Why StorageJanitor exists",
    "StorageJanitor began with one full Mac. System Data showed 127 GB, and macOS offered no way to see inside it. Working through it by hand gave back about 66 GB, most of it from caches that no storage screen named. The app does that work in one scan, and explains what it finds.",
    about_content,
    [],
    "About",
    ("See what's filling your Mac.", "Scanning is free. Nothing is removed until you've seen the list."),
    kind="AboutPage",
)

# ── Not found ───────────────────────────────────────────────────────────
missing_body = f"""      <section class="page-head stage">
        <div class="wrap">
          <h1>That page isn't here.</h1>
          <p class="answer">The address may have changed. These are the pages people look for most.</p>
        </div>
      </section>
      <section class="section">
        <div class="wrap">
          {hub_list([("/", "StorageJanitor", "What the app does, with screenshots."), ("/guides/", "Guides", "System Data, caches, snapshots and what to remove first."), ("/pricing/", "Pricing", "Free to scan; $9.99 once for the full version.")])}
        </div>
      </section>"""
page(
    "/404.html",
    "Page not found | StorageJanitor",
    "That page isn't here. Find the StorageJanitor home page, the guides to Mac storage, and pricing.",
    missing_body,
    [],
    ("See what's filling your Mac.", "Scanning is free. Nothing is removed until you've seen the list.", ("/", "See how it works")),
    listed=False,
)

# ── Machine-readable files ──────────────────────────────────────────────
urls = "".join(
    f"  <url>\n    <loc>{BASE}{path}</loc>\n    <lastmod>{modified}</lastmod>\n  </url>\n" for path, modified in LAST_MODIFIED.items()
)
with open(os.path.join(OUT, "sitemap.xml"), "w") as handle:
    handle.write(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}</urlset>\n')

# Everyone may read the site. The crawlers that feed search results and AI answers are named so that the
# intent is on record: OpenAI, Anthropic and Perplexity each say a site must allow their search crawler to
# be quoted in their answers. To keep the site out of AI training only, give GPTBot, ClaudeBot,
# Google-Extended and Applebot-Extended a group of their own with "Disallow: /".
CRAWLERS = [
    "Googlebot", "Bingbot", "DuckDuckBot", "Applebot",
    "OAI-SearchBot", "ChatGPT-User", "GPTBot",
    "Claude-SearchBot", "Claude-User", "ClaudeBot",
    "PerplexityBot", "Perplexity-User",
    "Google-Extended", "Applebot-Extended",
]  # fmt: skip
with open(os.path.join(OUT, "robots.txt"), "w") as handle:
    named = "".join(f"User-agent: {crawler}\n" for crawler in CRAWLERS)
    handle.write(f"User-agent: *\nAllow: /\n\n{named}Allow: /\n\nSitemap: {BASE}/sitemap.xml\n")

with open(os.path.join(OUT, INDEXNOW_KEY + ".txt"), "w") as handle:
    handle.write(INDEXNOW_KEY)

guide_lines = "\n".join(f"- [{name}]({BASE}{href}): {summary}" for href, name, summary in GUIDES + COMPARISONS)
with open(os.path.join(OUT, "llms.txt"), "w") as handle:
    handle.write(f"""# StorageJanitor

> {ONE_LINE}

## Facts

- Price: free to scan and to remove up to 2 GB in total. The full version is $9.99, a one-time purchase, with no subscription and no account.
- The free 2 GB is a one-time allowance, not a monthly one. It counts everything removed, including items moved to the Trash. An item bigger than what is left is skipped.
- Free version: the scan, a verdict and a reason on every item, the Trash and installer suggestion lists, and removal within the 2 GB allowance, which uninstalling apps counts toward.
- The full version adds: removal with no limit; fixes for local Time Machine snapshots and an oversized Spotlight index (the Spotlight rebuild asks for the Mac's password); every suggestion list; the list of what grew since an earlier scan (a day or more ago); an optional low-disk warning, checked hourly.
- Who it is for: any Mac owner whose disk is full, and developers. It explains photos, messages, backups, downloads and apps, and it recognizes Xcode, Docker, the npm, Yarn, pip, uv and Homebrew caches, build folders such as node_modules, and AI model stores.
- Platform: macOS on Apple Silicon (M1 and later). Scans the internal disk; external drives are not supported.
- Availability: coming soon. It is not available to download or buy yet; the prices here are what it will cost at launch.
- What it does: scans the whole disk, sorts usage into categories, splits "System Data" into app data, caches, system files and logs, and lists the biggest items with a plain-English explanation. The System Data figure is measured from the files, so it will not match System Settings exactly.
- Verdicts: every item is marked "Safe to delete", "Check first" or "Keep", with a reason.
- Removal: caches, logs and what is already in the Trash are deleted; anything else goes to the Trash; files of apps it can see are open are skipped; every removal is recorded in a history.
- Keep: items marked Keep cannot be selected. The one exception is uninstalling an app, which moves that app's own data to the Trash with it.
- Where removal works: only inside the home folder and the Applications folder. The two fixes in the full version (local snapshots, Spotlight index) act outside the home folder by asking macOS to do the work.
- Privacy: nothing leaves the Mac. No account, no telemetry. The only network request is the update check.
- Uninstalling: drag the app to the Trash; its own files are in `~/Library/Application Support/StorageJanitor`. A small note of how much of the free allowance has been used stays on the Mac, so reinstalling does not reset it.
- Not a Mac "cleaner" suite: no malware scanning, no performance tools.
- Not related to the KDE Akonadi component of the same name.

## Pages

- [Home]({BASE}/): what the app does, with screenshots
{guide_lines}
- [Pricing]({BASE}/pricing/): free to scan, $9.99 once for the full version
- [What it touches, and what it never touches]({BASE}/what-it-touches/): what it removes and what it leaves alone, in plain words
- [About]({BASE}/about/): why the app exists, the rules it works by, and what it checks before removing
- [All guides]({BASE}/guides/)
""")

with open(os.path.join(OUT, "favicon.svg"), "w") as handle:
    handle.write(MARK.replace(' aria-hidden="true"', ' xmlns="http://www.w3.org/2000/svg"'))
print("built", len(LAST_MODIFIED), "pages, 404.html, sitemap.xml, robots.txt and llms.txt")
