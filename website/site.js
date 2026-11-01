// StorageJanitor website. Everything here is an extra: each page reads and works without it.
// Kept by hand, like style.css; the pages themselves come from scripts/build_website.py.
(() => {
  // Tells the stylesheet the script is running, so nothing waits on it in vain.
  document.documentElement.classList.add("ready");

  // The hero's screenshot becomes the real app, working on made-up data, where the app's window fits.
  const demoWindow = document.querySelector("[data-demo]");
  if (demoWindow && window.matchMedia("(min-width: 900px)").matches) {
    const frame = document.createElement("iframe");
    frame.src = demoWindow.dataset.demo;
    frame.title = "A working demo of StorageJanitor, with made-up data";
    frame.allow = "clipboard-write";
    frame.addEventListener("load", () => {
      demoWindow.querySelector("picture")?.remove();
      frame.classList.add("is-ready");
      const caption = demoWindow.parentElement.querySelector("figcaption");
      if (caption) {
        caption.textContent = "This is the app, working. Click anything: the Mac is made up, and nothing on yours is read or changed. ";
        const fullSize = document.createElement("a");
        fullSize.href = demoWindow.dataset.demo;
        fullSize.textContent = "Open it full size";
        caption.append(fullSize);
      }
    });
    demoWindow.append(frame);
  }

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
