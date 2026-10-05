"""Generates the website pages, sitemap, llms.txt and favicon.svg into website/.

Run: python3 scripts/build_website.py website
The output is committed; Vercel serves it as-is (no build step there). style.css and img/ are hand-kept.
"""
import datetime
import json
import os
import sys

OUT = sys.argv[1] if len(sys.argv) > 1 else os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "website")
BASE = "https://storage-janitor.vercel.app"
DOWNLOAD = "https://github.com/IMPrimph/storage-janitor/releases/latest"
# When the articles first went up. Never changes.
PUBLISHED = "2026-10-01"
# When each page's content last changed. Bump only the pages you edit.
LAST_MODIFIED = {
    "/": "2026-10-01",
    "/what-is-system-data-on-mac/": "2026-10-01",
    "/mac-storage-full/": "2026-10-01",
    "/storagejanitor-vs-daisydisk/": "2026-10-01",
    "/storagejanitor-vs-cleanmymac/": "2026-10-01",
    "/pricing/": "2026-10-01",
    "/what-it-touches/": "2026-10-01",
}
# When the competitor prices and features were last read from the linked sources.
COMPETITORS_CHECKED = "1 October 2026"
DAISYDISK_SITE = "https://daisydiskapp.com/"
CLEANMYMAC_STORE = "https://apps.apple.com/us/app/cleanmymac/id1339170533?mt=12"
DAISYDISK_PRICE = "$9.99 once, free trial, up to 5 personal Macs"
CLEANMYMAC_PRICE = "7-day free trial; $39.99 a year or $9.99 a month"
KEEP_EXCEPTION = "(except an app's own data when you uninstall that app)"
ONE_LINE = (
    "StorageJanitor is a Mac app that shows what is using your disk, explains each item in plain English "
    "(including System Data), says what is safe to delete, and removes only what you choose. "
    "Free to scan and to remove up to 2 GB in total; $9.99 once for the full version."
)


def long_date(iso_date):
    return datetime.date.fromisoformat(iso_date).strftime("%-d %B %Y")

MARK = (
    '<svg viewBox="0 0 64 64" aria-hidden="true"><rect width="64" height="64" rx="15" fill="#16181d"/>'
    '<rect x="8" y="21" width="20" height="22" rx="4" fill="#fff"/>'
    '<rect x="32" y="21" width="10" height="22" rx="4" fill="#8b8d98"/>'
    '<rect x="46" y="21" width="10" height="22" rx="4" fill="#3dd68c"/></svg>'
)

NAV = [
    ("/what-is-system-data-on-mac/", "System Data"),
    ("/storagejanitor-vs-daisydisk/", "vs DaisyDisk"),
    ("/storagejanitor-vs-cleanmymac/", "vs CleanMyMac"),
    ("/pricing/", "Pricing"),
]
FOOT = [
    ("/what-is-system-data-on-mac/", "What is System Data?"),
    ("/mac-storage-full/", "Mac storage full"),
    ("/storagejanitor-vs-daisydisk/", "vs DaisyDisk"),
    ("/storagejanitor-vs-cleanmymac/", "vs CleanMyMac"),
    ("/pricing/", "Pricing"),
    ("/what-it-touches/", "What it touches"),
]


# The demo disk, drawn natively for phones where a screenshot of the bar would be unreadable.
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


def disk_bar():
    total = sum(size for _, size, _, _ in DISK) + DISK_FREE
    before = sum(size for _, size, _, system in DISK[: next(i for i, part in enumerate(DISK) if part[3])])
    system = [part for part in DISK if part[3]]
    system_total = sum(size for _, size, _, _ in system)
    blocks = "".join(f'<span style="flex:{size};background:{color}"></span>' for _, size, color, _ in DISK)
    # Name the three largest blocks and every System Data part; the rest are slivers.
    named = DISK[:3] + system
    legend = "".join(
        f'<li><span class="chip" style="background:{color}"></span>{name} <b>{size} GB</b></li>' for name, size, color, _ in named
    )
    return (
        f'<figure class="diskbar" role="img" aria-label="A 245 GB disk as one bar. System Data, {system_total:.1f} GB, is split into '
        f'app data, app caches, system files and logs.">'
        f'<div class="diskbar-rail"><div class="diskbar-bracket" style="left:{before / total * 100:.1f}%;width:{system_total / total * 100:.1f}%">'
        f"<span>What macOS calls System Data · {system_total:.1f} GB</span></div></div>"
        f'<div class="diskbar-row">{blocks}<span class="free" style="flex:{DISK_FREE}"></span></div>'
        f'<ul class="diskbar-legend">{legend}</ul>'
        f"<figcaption>{DEMO_CAPTION} Measured from the files, so it won't match System Settings exactly.</figcaption></figure>"
    )


DEMO_CAPTION = "From a demo scan, not a real Mac."
# The home screen capture shows suggestion lists the free version keeps closed.
FULL_VERSION_CAPTION = DEMO_CAPTION + " Shown: the full version."


def window(name, alt, eager=False, caption=DEMO_CAPTION):
    loading = 'fetchpriority="high"' if eager else 'loading="lazy"'
    note = f"<figcaption>{caption}</figcaption>"
    # The storage screen has no phone crop: phones get the natively drawn bar instead.
    phone = name != "space"
    phone_sources = (
        f'<source srcset="/img/{name}-phone-dark.webp" media="(max-width: 700px) and (prefers-color-scheme: dark)" />'
        f'<source srcset="/img/{name}-phone-light.webp" media="(max-width: 700px)" />'
        if phone
        else ""
    )
    figure = (
        f'<figure class="shot{"" if phone else " wide-only"}"><div class="window"><picture>'
        f"{phone_sources}"
        f'<source srcset="/img/{name}-dark.webp" media="(prefers-color-scheme: dark)" />'
        f'<img src="/img/{name}-light.webp" width="2240" height="1440" alt="{alt}" {loading} />'
        f"</picture></div>{note}</figure>"
    )
    return figure if phone else figure + disk_bar()


FIRST_LAUNCH_CAVEAT = '<p class="hero-terms hero-caveat">Not notarized by Apple yet: the first launch needs one Terminal command. <a href="/#first-launch">How</a>.</p>'


def download_block(secondary=None):
    second = f'<a class="button button-quiet" href="{secondary[0]}">{secondary[1]}</a>' if secondary else ""
    return (
        f'<div class="hero-actions"><a class="button button-primary" href="{DOWNLOAD}">Download for Mac'
        f"</a>{second}</div>"
        f'<p class="hero-terms"><b>Free to scan and to remove up to 2 GB in total.</b> The full version is $9.99 once. For Apple Silicon Macs.</p>'
        + FIRST_LAUNCH_CAVEAT
    )


def faq_html(items):
    # The first-launch answer is the target of the link under every download button, so it starts open.
    rows = "".join(
        f"<details{' id=\"first-launch\" open' if item[1] == NOT_NOTARIZED else ''}>"
        f"<summary>{item[0]}</summary><p>{' '.join(item[1:])}</p></details>"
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


APP_SCHEMA = {
    "@type": "SoftwareApplication",
    "name": "StorageJanitor",
    "applicationCategory": "UtilitiesApplication",
    "operatingSystem": "macOS (Apple Silicon)",
    "description": ONE_LINE,
    "url": BASE + "/",
    "image": BASE + "/og.png",
    "downloadUrl": DOWNLOAD,
    "offers": [
        {"@type": "Offer", "price": "0", "priceCurrency": "USD", "description": "Free version: scan, and remove up to 2 GB in total"},
        {"@type": "Offer", "price": "9.99", "priceCurrency": "USD", "description": "Full version, one-time purchase"},
    ],
}
PUBLISHER = {"@type": "Organization", "name": "StorageJanitor", "url": BASE + "/"}


def label_cells(html):
    import re

    def label_table(match):
        table = match.group(0)
        labels = re.findall(r"<th>(.*?)</th>", table.split("</thead>")[0])[1:]

        def label_row(row):
            cells = iter(labels)
            return re.sub(r"<td", lambda cell: f'<td data-label="{next(cells, "")}"', row.group(0))

        head, body = table.split("</thead>")
        return head + "</thead>" + re.sub(r"<tr>.*?</tr>", label_row, body, flags=re.S)

    return re.sub(r"<table>.*?</table>", label_table, html, flags=re.S)


def page(path, title, description, body, schema, current=None, og_type="website"):
    assert len(description) <= 160, f"{path}: meta description is {len(description)} characters, over 160"
    url = BASE + path
    links = "".join(
        f'<a href="{href}"{" aria-current=\"page\"" if href == current else ""}>{label}</a>' for href, label in NAV
    )
    foot = "".join(f'<a href="{href}">{label}</a>' for href, label in FOOT)
    graph = json.dumps({"@context": "https://schema.org", "@graph": schema}, indent=2)
    html = f"""<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>{title}</title>
    <meta name="description" content="{description}" />
    <link rel="canonical" href="{url}" />
    <meta name="robots" content="index, follow" />
    <meta name="theme-color" content="#ffffff" media="(prefers-color-scheme: light)" />
    <meta name="theme-color" content="#111214" media="(prefers-color-scheme: dark)" />
    <link rel="icon" href="/favicon.ico" sizes="32x32" />
    <link rel="icon" type="image/svg+xml" href="/favicon.svg" />
    <link rel="apple-touch-icon" href="/apple-touch-icon.png" />
    <meta property="og:site_name" content="StorageJanitor" />
    <meta property="og:title" content="{title}" />
    <meta property="og:description" content="{description}" />
    <meta property="og:type" content="{og_type}" />
    <meta property="og:url" content="{url}" />
    <meta property="og:image" content="{BASE}/og.png" />
    <meta property="og:image:width" content="1200" />
    <meta property="og:image:height" content="630" />
    <meta name="twitter:card" content="summary_large_image" />
    <script type="application/ld+json">
{graph}
    </script>
    <link rel="preload" href="/fonts/sofia-sans-extra-condensed-latin-800-normal.woff2" as="font" type="font/woff2" crossorigin />
    <link rel="stylesheet" href="/style.css" />
  </head>
  <body>
    <a class="skip" href="#main">Skip to content</a>
    <header class="nav">
      <div class="wrap nav-inner">
        <a class="brand" href="/">{MARK}StorageJanitor</a>
        <nav class="nav-links" aria-label="Main">{links}</nav>
        <a class="button button-primary button-small" href="{DOWNLOAD}">Download</a>
      </div>
    </header>
    <main id="main">
{body}
    </main>
    <footer class="footer">
      <div class="wrap footer-inner">
        <a class="brand" href="/">{MARK}StorageJanitor</a>
        <nav aria-label="Pages">{foot}</nav>
        <p class="footer-note">A storage explainer for Apple Silicon Macs. Free to scan; $9.99 once for the full version. Nothing leaves your Mac.</p>
      </div>
    </footer>
  </body>
</html>
"""
    html = label_cells(html)
    target = os.path.join(OUT, path.strip("/"), "index.html")
    os.makedirs(os.path.dirname(target), exist_ok=True)
    with open(target, "w") as handle:
        handle.write(html)


def article(path, title, description, h1, answer, content, faqs, crumb):
    body = f"""      <header class="article-head">
        <div class="wrap">
          <p class="crumbs"><a href="/">StorageJanitor</a> / {crumb}</p>
          <h1>{h1}</h1>
          <p class="answer">{answer}</p>
          <p class="updated">Updated {long_date(LAST_MODIFIED[path])} · Free to scan · $9.99 once · <a href="/">What is StorageJanitor?</a></p>
        </div>
      </header>
      <article class="article">
        <div class="wrap">
{content}
          <h2>Questions people ask</h2>
          {faq_html(faqs)}
        </div>
      </article>"""
    schema = [
        {
            "@type": "Article",
            "headline": h1,
            "description": description,
            "datePublished": PUBLISHED,
            "dateModified": LAST_MODIFIED[path],
            "image": BASE + "/og.png",
            "author": PUBLISHER,
            "publisher": PUBLISHER,
            "mainEntityOfPage": BASE + path,
        },
        {
            "@type": "BreadcrumbList",
            "itemListElement": [
                {"@type": "ListItem", "position": 1, "name": "StorageJanitor", "item": BASE + "/"},
                {"@type": "ListItem", "position": 2, "name": crumb, "item": BASE + path},
            ],
        },
        faq_schema(faqs),
        APP_SCHEMA,
    ]
    page(path, title, description, body, schema, current=path, og_type="article")


def pitch(heading, text):
    return f"""          <section class="pitch wide">
            <h2>{heading}</h2>
            <p>{text}</p>
            {download_block(("/", "See how it works"))}
          </section>"""


NOT_NOTARIZED = (
    "StorageJanitor isn't notarized by Apple yet, so macOS blocks the first launch. After moving it to Applications, "
    "run <code>xattr -cr /Applications/StorageJanitor.app</code> once in Terminal, then open it normally."
)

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
    ("Why does macOS block the app the first time I open it?", NOT_NOTARIZED),
    (
        "How do I uninstall StorageJanitor?",
        "If you turned on the low-disk warning, turn it off in Settings first. Then drag StorageJanitor from "
        "Applications to the Trash. To remove its own files too (the removal history, your license key and the "
        "sizes from past scans), delete the folder <code>~/Library/Application Support/StorageJanitor</code>.",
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

home_body = f"""      <section class="hero">
        <div class="wrap">
          <h1><span>See what's filling your Mac.</span> <span>Free up what's <span class="safe-word" style="display:inline">safe</span>.</span></h1>
          <p class="hero-lead">StorageJanitor scans your whole disk, explains every big item in plain English, System Data included, and removes only what you choose.</p>
          {download_block(("#how", "See how it works"))}
          {window("home", "StorageJanitor showing 12.4 GB safe to delete right now, with suggestions for iPhone backups, large old files and unused apps", eager=True, caption=FULL_VERSION_CAPTION)}
        </div>
      </section>

      <section class="section" id="how">
        <div class="wrap feature">
          <div class="feature-text">
            <h2>System Data, opened up.</h2>
            <p class="section-lead">macOS shows one grey block and no way in. StorageJanitor splits it into app data, caches, system files and logs, then lists the biggest things on your Mac with what each one is.</p>
          </div>
          <ul class="points">
              <li><b>The whole disk adds up</b>Every gigabyte lands in a named category. Space the app couldn't read is shown as such, not hidden.</li>
              <li><b>Plain names, not folder paths</b>"Chrome cache" and "iPhone backup", with the real path one click away.</li>
              <li><b>Measured the way Finder measures</b>Sizes are bytes on disk, in decimal GB. The System Data figure is added up from the files themselves, so it won't match System Settings exactly.</li>
          </ul>
          {window("space", "The What's using space screen: a storage bar split into categories, with System Data labelled at 46.4 GB and a list of the biggest items")}
        </div>
      </section>

      <section class="section band">
        <div class="wrap">
          <h2>Is it safe to delete? Every item gets a verdict.</h2>
          <p class="section-lead">You shouldn't need to know what a folder is to decide about it. Each item says what it is, why it is or isn't safe to remove, and what happens if you do.</p>
          <ul class="ledger">
            <li><span class="ledger-name">Chrome cache<span class="ledger-why">Chrome downloads it again as you browse. Bookmarks, passwords and history are stored elsewhere.</span></span><span class="verdict safe">Safe to delete</span><span class="ledger-size">4.6 GB</span></li>
            <li><span class="ledger-name">Logs<span class="ledger-why">Diagnostic records apps write. Only useful when reporting a problem to a developer.</span></span><span class="verdict safe">Safe to delete</span><span class="ledger-size">1.0 GB</span></li>
            <li><span class="ledger-name">iPhone backup<span class="ledger-why">Often safe if the phone also backs up to iCloud. Goes to the Trash, so you can get it back.</span></span><span class="verdict review">Check first</span><span class="ledger-size">18.9 GB</span></li>
            <li><span class="ledger-name">Left behind by a deleted app<span class="ledger-why">Settings and caches from an app that is no longer on this Mac. Goes to the Trash.</span></span><span class="verdict review">Check first</span><span class="ledger-size">1.2 GB</span></li>
            <li><span class="ledger-name">Photos library<span class="ledger-why">Your photos and videos. StorageJanitor never removes it.</span></span><span class="verdict keep">Keep</span><span class="ledger-size">48.2 GB</span></li>
            <li><span class="ledger-name">Messages attachments<span class="ledger-why">Photos and files from your conversations. Never removed.</span></span><span class="verdict keep">Keep</span><span class="ledger-size">7.6 GB</span></li>
          </ul>
          <p class="ledger-note">Example sizes from a demo scan. Yours will differ.</p>
        </div>
      </section>

      <section class="section">
        <div class="wrap feature">
          <div class="feature-text">
            <h2>Nothing is removed without you seeing it first.</h2>
            <p class="section-lead">One button frees everything marked safe. Before it runs, you get the exact list.</p>
          </div>
          <ul class="points">
              <li><b>Deleted, or moved to the Trash</b>Caches, logs and what is already in your Trash are deleted. Everything else is moved to the Trash, where you can drag it back out; the space is freed when you empty it.</li>
              <li><b>Open apps are left alone</b>If StorageJanitor can see that an app is open, its files are skipped until you quit it.</li>
              <li><b>A record of every removal</b>History lists what was removed, when, and where it was.</li>
              <li><b>Rules you can read</b><a href="/what-it-touches/">Every location the app recognizes</a>, with its verdict and the reason.</li>
              <li><b>Nothing leaves your Mac</b>No account and no telemetry. The only network request is the update check. The sizes from your last few scans are kept on your Mac, so it can show what grew.</li>
          </ul>
          {window("review", "The review sheet listing each item that will be deleted, with its plain name, path and size, and an option to move everything to the Trash instead")}
        </div>
      </section>

      <section class="section band">
        <div class="wrap">
          <h2>How it compares.</h2>
          <p class="section-lead">Two well-known Mac storage apps, and where StorageJanitor differs. Their columns say only what their own pages say, checked {COMPETITORS_CHECKED}.</p>
          <div class="table-scroll">
            <table>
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

      <section class="section price" id="pricing">
        <div class="wrap">
          <p class="price-figure">$9.99<small>once</small></p>
          <p class="section-lead">Scanning is free, and so is removing up to 2 GB in total. One price unlocks the rest. No subscription and no account.</p>
          <ul class="included">
            <li>Unlimited removal</li><li>Fixes for snapshots and the Spotlight index</li><li>Every suggestion list</li><li>What grew since an earlier scan</li><li>A low-disk warning</li>
          </ul>
          <div class="hero-actions"><a class="button button-primary" href="{DOWNLOAD}">Download for Mac</a><a class="button button-quiet" href="/pricing/">Free and paid, compared</a></div>
        </div>
      </section>

      <section class="section band">
        <div class="wrap">
          <h2>Questions.</h2>
          {faq_html(HOME_FAQ)}
          <div class="guides">
            <a href="/what-is-system-data-on-mac/">What is System Data on Mac?</a>
            <a href="/mac-storage-full/">Mac storage full: what to remove first</a>
          </div>
        </div>
      </section>"""

page(
    "/",
    "StorageJanitor: see what's filling your Mac and free up what's safe",
    "A Mac app that explains what is using your disk, including System Data, says what is safe to delete, and removes only what you choose. Free to scan.",
    home_body,
    [APP_SCHEMA, faq_schema(HOME_FAQ), {"@type": "WebSite", "name": "StorageJanitor", "url": BASE + "/"}],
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
          <p>Open <strong>System Settings → General → Storage</strong> and you'll see categories such as Applications, Documents and Photos, and then System Data. macOS works out the named categories first. System Data is what remains: used space that didn't fit anywhere else. Howard Oakley of The Eclectic Light Company describes it as a category of leftovers, not a real one (<a href="https://eclecticlight.co/2025/02/11/what-is-system-data-in-storage-settings/">source</a>).</p>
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
          <p>On a developer's Mac the largest parts are often tools: Xcode build files and simulators, Docker disk images, and package manager caches for npm, Yarn or pip.</p>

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
            <li><strong>Clear your browser's cache</strong> from the browser's own settings.</li>
            <li><strong>Check local snapshots.</strong> In Terminal, <code>tmutil listlocalsnapshots /</code> lists them. macOS removes them on its own when space runs low, so only delete one by hand (<code>tmutil deletelocalsnapshots</code> followed by its date) if you need the space now.</li>
            <li><strong>Remove data left by apps you've deleted.</strong> Look in <code>~/Library/Application Support</code> for folders named after apps you no longer have.</li>
          </ol>

          <h2>How StorageJanitor shows it</h2>
          <p>StorageJanitor scans the whole disk and draws one bar. The part macOS calls System Data is bracketed and split into app data, caches, system files and logs. Below it, the biggest items are listed with a plain name and a verdict.</p>
          <p>This figure is measured from the files themselves, so it won't match System Settings exactly. Developer tools, device backups and snapshots, which macOS also counts as System Data, are shown as their own categories.</p>
          <div class="wide">{window("space", "StorageJanitor's storage bar with System Data bracketed at 46.4 GB and split into named parts, above a list of the biggest items with verdicts")}</div>
{pitch("See what's in your System Data", "One scan shows what each part is and which items are safe to remove. Nothing is removed until you've seen the list.")}"""
article(
    "/what-is-system-data-on-mac/",
    "What is System Data on Mac, and what's safe to delete?",
    "System Data is everything macOS can't sort into another storage category: app data, caches, logs and snapshots. What's inside and what is safe to delete.",
    "What is System Data on Mac, and what's safe to delete?",
    "System Data is the storage category macOS uses for everything it can't sort into another category. It is mostly app data, caches, logs, local snapshots and system files. Caches, logs and the Trash are safe to delete. App data is not.",
    system_data_content,
    system_data_faq,
    "What is System Data on Mac?",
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
            <li><strong>Clear browser caches.</strong> In Chrome: Settings → Privacy and security → Delete browsing data → Cached images and files. Safari and Firefox have the same option.</li>
            <li><strong>Restart.</strong> This clears temporary files and swap space.</li>
          </ol>
          <h3>Check first</h3>
          <ol class="steps">
            <li><strong>Old iPhone and iPad backups.</strong> In Finder, select your device, then Manage Backups. A backup can be 10 GB or more. Keep it unless the device also backs up to iCloud.</li>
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
          <div class="wide">{window("home", "StorageJanitor's home screen: 12.4 GB safe to delete right now, followed by suggestions with sizes", caption=FULL_VERSION_CAPTION)}</div>
{pitch("Find out what's safe to remove", "Scan your whole disk and see the list before anything is removed. Items you might want back go to the Trash.")}"""
article(
    "/mac-storage-full/",
    "Mac storage full? What to remove first, and what to leave",
    "When your Mac says storage is full: what is safe to remove first, what to check before deleting, and what to leave alone. Step by step.",
    "Mac storage full? What to remove first, and what to leave",
    "When a Mac's storage is full, start with what you can't lose: empty the Trash, delete used installers in Downloads and clear browser caches. Then check old iPhone backups, unused apps and large old files. Leave system folders and app data alone.",
    full_content,
    full_faq,
    "Mac storage full",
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
          <p><strong>Choose StorageJanitor</strong> if you want to know what is safe to remove without researching each folder, or if System Data is what's filling your disk.</p>
{pitch("See what's safe to delete on your Mac", "StorageJanitor explains each large item and removes only what you choose.")}"""
article(
    "/storagejanitor-vs-daisydisk/",
    "StorageJanitor vs DaisyDisk: which Mac storage app to choose",
    "DaisyDisk maps your disk; StorageJanitor explains each item and says what is safe to delete. Both are $9.99 once. An honest comparison.",
    "StorageJanitor vs DaisyDisk",
    "Both cost $9.99 once. DaisyDisk shows a visual map of your disk, protects system files and leaves the rest for you to judge. StorageJanitor explains each large item, gives it a verdict, and removes what you choose. DaisyDisk also scans external drives; StorageJanitor doesn't.",
    daisy_content,
    daisy_faq,
    "StorageJanitor vs DaisyDisk",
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
          <p><strong>Choose StorageJanitor</strong> if your problem is a full disk, you want to understand what is using it, and you'd rather pay once.</p>
{pitch("See what is using your disk, free", "Scanning costs nothing. If you want everything it can do, it is $9.99 once, with no subscription.")}"""
article(
    "/storagejanitor-vs-cleanmymac/",
    "StorageJanitor vs CleanMyMac: a one-time-price alternative",
    "CleanMyMac is an all-in-one Mac suite. StorageJanitor only handles storage, explains each item, and costs $9.99 once. An honest comparison.",
    "StorageJanitor vs CleanMyMac",
    "CleanMyMac is an all-in-one suite for cleanup, malware protection and performance, sold by subscription (from $39.99 a year or $9.99 a month) or as a one-time purchase for one major version. StorageJanitor does one thing: it explains what is using your disk and removes what you choose, for $9.99 once. If you only need disk space back, StorageJanitor costs less; if you want a full maintenance suite, CleanMyMac covers more.",
    cmm_content,
    cmm_faq,
    "StorageJanitor vs CleanMyMac",
)

# ── Pricing ─────────────────────────────────────────────────────────────
pricing_faq = [
    ("How much does StorageJanitor cost?", "It is free to scan and to remove up to 2 GB in total. The full version is $9.99, paid once."),
    (
        "Does the 2 GB reset?",
        "No. It is a one-time allowance across everything you remove, including items moved to the Trash. An item "
        "bigger than what is left is skipped.",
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
    ("Why does macOS block the first launch?", NOT_NOTARIZED),
]
pricing_body = f"""      <section class="section price">
        <div class="wrap">
          <h1>StorageJanitor pricing</h1>
          <p class="price-figure">$9.99<small>once</small></p>
          <p class="section-lead">StorageJanitor is free to scan and to remove up to 2 GB in total. The full version is $9.99, paid once, with no subscription and no account.</p>
          <div class="hero-actions"><a class="button button-primary" href="{DOWNLOAD}">Download for Mac</a><a class="button button-quiet" href="/">See how it works</a></div>
          <p class="hero-terms">For Apple Silicon Macs.</p>
          {FIRST_LAUNCH_CAVEAT}
        </div>
      </section>
      <section class="section band">
        <div class="wrap">
          <h2>Free and full, side by side.</h2>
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
          <h2>What similar apps cost.</h2>
          <p class="section-lead">Prices as listed on {COMPETITORS_CHECKED}.</p>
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
        <div class="wrap">
          <h2>Questions.</h2>
          {faq_html(pricing_faq)}
        </div>
      </section>"""
page(
    "/pricing/",
    "StorageJanitor pricing: free to scan, $9.99 once for everything",
    "StorageJanitor is free to scan and to remove up to 2 GB. The full version is $9.99 once, no subscription. See what each includes.",
    pricing_body,
    [APP_SCHEMA, faq_schema(pricing_faq)],
    current="/pricing/",
)

# ── What it knows, and what it never touches ───────────────────────────
# Generated from the app's own knowledge base, so the page can't drift from what ships.
KNOWLEDGE = json.load(open(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "crates", "core", "src", "locations.json")))
VERDICT_LABEL = {"safe": ("safe", "Safe to delete"), "review": ("review", "Check first"), "keep": ("keep", "Keep")}
rule_sections = []


def outside_note(location):
    # Removal only works inside the home folder and Applications, whatever the verdict says.
    removable_place = location["path"].startswith(("~", "/Applications"))
    return "" if location["verdict"] == "keep" or removable_place else " Outside your home folder, so it is shown but can't be removed."


for category in KNOWLEDGE["categories"]:
    rows = [location for location in KNOWLEDGE["locations"] if location["category"] == category["id"]]
    if not rows:
        continue
    lines = "".join(
        f'<li><span class="ledger-name">{location["title"]}<span class="ledger-why">{location["description"]}'
        f'{" " + location["why"] if location.get("why") else ""}{outside_note(location)} <code>{location["path"]}</code></span></span>'
        f'<span class="verdict {VERDICT_LABEL[location["verdict"]][0]}">{VERDICT_LABEL[location["verdict"]][1]}</span></li>'
        for location in rows
    )
    rule_sections.append(f'          <h2>{category["name"]}</h2>\n          <ul class="ledger verdicts wide">{lines}</ul>')
counts = {verdict: sum(location["verdict"] == verdict for location in KNOWLEDGE["locations"]) for verdict in VERDICT_LABEL}
touches_faq = [
    (
        "What will StorageJanitor delete?",
        "Only items you select. Items marked Safe to delete are deleted: apps rebuild them, or they were already "
        "in the Trash. Items marked Check first are moved to the Trash. Items marked Keep can't be selected "
        f"{KEEP_EXCEPTION}.",
    ),
    (
        "What happens to a folder it doesn't recognize?",
        "It is shown with its size and treated as Keep. Nothing is offered for removal unless a rule on this page "
        "says what it is.",
    ),
    (
        "Does it delete system files?",
        "Not as files. Removal only works inside your home folder and the Applications folder, and never on "
        "files owned by macOS. The full version has two separate fixes that ask macOS to do the work: removing "
        "local Time Machine snapshots and rebuilding the Spotlight index. Each says what will happen before you confirm.",
    ),
]
touches_content = f"""          <h2>How to read this page</h2>
          <p>These are the app's rules, generated from the same file the app ships with. There are {len(KNOWLEDGE["locations"])} of them: {counts["safe"]} marked Safe to delete, {counts["review"]} Check first and {counts["keep"]} Keep. A more specific rule wins over a broader one, so a cache inside a protected folder is still treated as a cache.</p>
          <p>On top of these, the app recognizes build folders in code projects by their shape (<code>node_modules</code>, Rust and Java <code>target</code>, Python environments), caches inside Electron apps, large files unchanged for six months, and data left by apps that are no longer installed. Build output that a build tool recreates (Rust, Java and Swift build folders, framework build caches) and app caches are Safe to delete. <code>node_modules</code>, Python environments, CocoaPods, Terraform folders, large old files and data left by removed apps are Check first, so they go to the Trash.</p>
          <div class="callout note"><p><strong>What removal never does:</strong> remove anything you didn't select, remove files outside your home folder and Applications, follow a link out of your home folder, or remove files of an app it can see is open. Items marked Keep can't be selected {KEEP_EXCEPTION}.</p></div>
{chr(10).join(rule_sections)}
{pitch("See these rules applied to your Mac", "Scanning is free. Nothing is removed until you have seen the list.")}"""
article(
    "/what-it-touches/",
    "What StorageJanitor knows, and what it never touches",
    "Every location StorageJanitor recognizes on a Mac, with its verdict (Safe to delete, Check first or Keep) and the reason. Generated from the app's own rules.",
    "What StorageJanitor knows, and what it never touches",
    f"StorageJanitor only offers to remove what one of its {len(KNOWLEDGE['locations'])} rules recognizes. Everything else is shown with its size and left alone. This page lists every rule, its verdict and the reason.",
    touches_content,
    touches_faq,
    "What it touches",
)

# ── Machine-readable files ──────────────────────────────────────────────
urls = "".join(
    f"  <url>\n    <loc>{BASE}{path}</loc>\n    <lastmod>{modified}</lastmod>\n  </url>\n" for path, modified in LAST_MODIFIED.items()
)
with open(os.path.join(OUT, "sitemap.xml"), "w") as handle:
    handle.write(f'<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n{urls}</urlset>\n')

with open(os.path.join(OUT, "llms.txt"), "w") as handle:
    handle.write(f"""# StorageJanitor

> {ONE_LINE}

## Facts

- Price: free to scan and to remove up to 2 GB in total. The full version is $9.99, a one-time purchase, with no subscription and no account.
- The free 2 GB is a one-time allowance, not a monthly one. It counts everything removed, including items moved to the Trash. An item bigger than what is left is skipped.
- Free version: the scan, a verdict and a reason on every item, uninstalling apps, the Trash and installer suggestion lists, and removal within the 2 GB allowance.
- The full version adds: removal with no limit; fixes for local Time Machine snapshots and an oversized Spotlight index (the Spotlight rebuild asks for the Mac's password); every suggestion list; the list of what grew since an earlier scan (a day or more ago); an optional low-disk warning, checked hourly.
- Platform: macOS on Apple Silicon (M1 and later). Scans the internal disk; external drives are not supported.
- First launch: the app is not notarized by Apple yet. After moving it to Applications, run `xattr -cr /Applications/StorageJanitor.app` once in Terminal.
- What it does: scans the whole disk, sorts usage into categories, splits "System Data" into app data, caches, system files and logs, and lists the biggest items with a plain-English explanation. The System Data figure is measured from the files, so it will not match System Settings exactly.
- Verdicts: every item is marked "Safe to delete", "Check first" or "Keep", with a reason.
- Removal: caches, logs and what is already in the Trash are deleted; anything else goes to the Trash; files of apps it can see are open are skipped; every removal is recorded in a history.
- Keep: items marked Keep cannot be selected. The one exception is uninstalling an app, which moves that app's own data to the Trash with it.
- Where removal works: only inside the home folder and the Applications folder. The two fixes in the full version (local snapshots, Spotlight index) act outside the home folder by asking macOS to do the work.
- Privacy: nothing leaves the Mac. No account, no telemetry. The only network request is the update check.
- Uninstalling: drag the app to the Trash; its own files are in `~/Library/Application Support/StorageJanitor`.
- Not a Mac "cleaner" suite: no malware scanning, no performance tools.
- Not related to the KDE Akonadi component of the same name.

## Pages

- [Home]({BASE}/): what the app does, with screenshots
- [What is System Data on Mac?]({BASE}/what-is-system-data-on-mac/): what System Data contains and what is safe to delete
- [Mac storage full]({BASE}/mac-storage-full/): what to remove first and what to leave alone
- [StorageJanitor vs DaisyDisk]({BASE}/storagejanitor-vs-daisydisk/): comparison, both $9.99 once
- [StorageJanitor vs CleanMyMac]({BASE}/storagejanitor-vs-cleanmymac/): comparison with the all-in-one suite
- [Pricing]({BASE}/pricing/): free to scan, $9.99 once for the full version
- [What it knows, and what it never touches]({BASE}/what-it-touches/): every location the app recognizes, with its verdict
""")

with open(os.path.join(OUT, "favicon.svg"), "w") as handle:
    handle.write(MARK.replace(' aria-hidden="true"', ' xmlns="http://www.w3.org/2000/svg"'))
print("built", len(LAST_MODIFIED), "pages")
