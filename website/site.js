// StorageJanitor website. Everything here is an extra: each page reads and works without it.
// Kept by hand, like style.css; the pages themselves come from scripts/build_website.py.
(() => {
  // Tells the stylesheet the script is running, so nothing waits on it in vain.
  document.documentElement.classList.add("ready");

  // The bar: a rule under it once the page has moved, and the links behind a Menu button on small screens.
  const nav = document.querySelector("[data-nav]");
  if (nav) {
    const toggle = nav.querySelector(".nav-toggle");
    const markScrolled = () => nav.classList.toggle("is-scrolled", window.scrollY > 4);
    markScrolled();
    window.addEventListener("scroll", markScrolled, { passive: true });

    const setOpen = (open) => {
      toggle.setAttribute("aria-expanded", String(open));
      nav.classList.toggle("is-open", open);
    };
    toggle.hidden = false;
    toggle.addEventListener("click", () => setOpen(toggle.getAttribute("aria-expanded") !== "true"));
    nav.querySelector(".nav-links").addEventListener("click", (event) => {
      if (event.target.closest("a")) setOpen(false);
    });
    document.addEventListener("keydown", (event) => {
      if (event.key === "Escape") setOpen(false);
    });
  }

  // The storage bar: it opens when first scrolled to, then the switch shows System Data either way.
  const disk = document.querySelector("[data-disk]");
  if (disk) {
    const group = disk.querySelector(".switch");
    const buttons = [...group.querySelectorAll("button")];
    group.hidden = false;
    group.addEventListener("click", (event) => {
      const chosen = event.target.closest("button");
      if (!chosen) return;
      // From here the switch decides, not the opening animation.
      disk.classList.add("is-seen", "is-set");
      disk.classList.toggle("is-closed", chosen.dataset.view === "closed");
      buttons.forEach((button) => button.setAttribute("aria-pressed", String(button === chosen)));
    });
    if ("IntersectionObserver" in window) {
      const watcher = new IntersectionObserver(
        (entries) => {
          if (!entries.some((entry) => entry.isIntersecting)) return;
          disk.classList.add("is-seen");
          watcher.disconnect();
        },
        { threshold: 0.6 },
      );
      watcher.observe(disk.querySelector(".disk-bar"));
    } else {
      disk.classList.add("is-seen");
    }
  }

  // The example list: tick items as in the app and see what would be deleted and what would go to the Trash.
  const tryout = document.querySelector("[data-tryout]");
  if (tryout) {
    const boxes = [...tryout.querySelectorAll("input[type=checkbox]")];
    const summary = tryout.querySelector(".tryout-sum");
    const total = (verdict) =>
      boxes.filter((box) => box.checked && box.dataset.verdict === verdict).reduce((sum, box) => sum + Number(box.dataset.size), 0);
    const amount = (gigabytes) => (gigabytes > 0 ? `${gigabytes.toFixed(1)} GB` : "nothing");
    const update = () => {
      summary.querySelector("[data-now]").textContent = amount(total("safe"));
      summary.querySelector("[data-trash]").textContent = amount(total("review"));
    };
    summary.hidden = false;
    tryout.addEventListener("change", update);
    update();
  }

  // The rules page: search the rules, or show one verdict.
  const tools = document.querySelector("[data-rules]");
  if (tools) {
    const search = tools.querySelector("input");
    const filters = [...tools.querySelectorAll("[data-filter]")];
    const count = tools.querySelector(".rules-count");
    const empty = document.querySelector(".rules-empty");
    const groups = [...document.querySelectorAll(".rules-group")].map((group) => ({
      group,
      rules: [...group.querySelectorAll("li")].map((rule) => ({ rule, text: rule.textContent.toLowerCase() })),
    }));
    const all = groups.reduce((sum, { rules }) => sum + rules.length, 0);
    let verdict = "all";

    const apply = () => {
      const words = search.value.toLowerCase().split(/\s+/).filter(Boolean);
      let shown = 0;
      for (const { group, rules } of groups) {
        let shownHere = 0;
        for (const { rule, text } of rules) {
          const matches = (verdict === "all" || rule.dataset.verdict === verdict) && words.every((word) => text.includes(word));
          rule.hidden = !matches;
          if (matches) shownHere += 1;
        }
        group.hidden = shownHere === 0;
        shown += shownHere;
      }
      count.textContent = shown === all ? "" : `Showing ${shown} of ${all} rules`;
      empty.hidden = shown > 0;
    };

    tools.hidden = false;
    search.addEventListener("input", apply);
    tools.querySelector(".rules-filters").addEventListener("click", (event) => {
      const chosen = event.target.closest("[data-filter]");
      if (!chosen) return;
      verdict = chosen.dataset.filter;
      filters.forEach((filter) => filter.setAttribute("aria-pressed", String(filter === chosen)));
      apply();
    });
  }

  // Articles: mark the section being read in the contents list.
  const contents = document.querySelector(".toc ol");
  if (contents) {
    const links = new Map(
      [...contents.querySelectorAll("a")].map((link) => [decodeURIComponent(link.hash.slice(1)), link]),
    );
    const headings = [...links.keys()].map((id) => document.getElementById(id)).filter(Boolean);
    const mark = () => {
      // The section being read is the last heading that has passed the top third of the window.
      const line = window.innerHeight / 3;
      const current = headings.filter((heading) => heading.getBoundingClientRect().top <= line).pop() ?? headings[0];
      links.forEach((link, id) => {
        if (id === current?.id) link.setAttribute("aria-current", "true");
        else link.removeAttribute("aria-current");
      });
    };
    mark();
    window.addEventListener("scroll", mark, { passive: true });
  }
})();
