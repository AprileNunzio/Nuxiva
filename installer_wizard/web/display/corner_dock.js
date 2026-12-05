(() => {
  const GAP = 10;
  const TOP_CLEAR = 110;
  const SHARE = 0.45;
  const ROOMY = 1024;
  const SELECTOR = '[data-dock="bottom-right"]';
  let queued = false;
  let last = "";
  const folded = new WeakSet();

  const shown = (el) => {
    if (el.hidden) return false;
    const style = getComputedStyle(el);
    return style.display !== "none" && Number(style.opacity) > 0.05 && el.getBoundingClientRect().height > 0;
  };
  const rank = (el) => Number(el.dataset.dockOrder || 50);
  const partOf = (el) => (el.dataset.dockMeasure && el.querySelector(el.dataset.dockMeasure)) || el;
  const heightOf = (el) => partOf(el).getBoundingClientRect().height;
  const reserve = (el, on) => {
    const part = partOf(el);
    for (const node of new Set([el, part])) node.removeAttribute("data-desk-reserve");
    if (on) part.setAttribute("data-desk-reserve", "");
  };
  const clearance = () => {
    const probe = parseFloat(getComputedStyle(document.documentElement).getPropertyValue("--dock-clear"));
    return Number.isFinite(probe) ? probe : 0;
  };

  function floor(base) {
    let lift = 0;
    for (const el of document.querySelectorAll("[data-dock-floor]")) {
      if (el.hidden) continue;
      const r = el.getBoundingClientRect();
      if (r.height > 0 && r.top > window.innerHeight * 0.6 && r.top < window.innerHeight) lift = Math.max(lift, window.innerHeight - r.top - base + GAP);
    }
    return Math.max(0, lift);
  }

  function arrange() {
    queued = false;
    const items = [...document.querySelectorAll(SELECTOR)].sort((a, b) => rank(a) - rank(b));
    const base = 16 + clearance();
    let offset = floor(base);
    for (const el of items) {
      if (!shown(el)) { reserve(el, false); continue; }
      let h = heightOf(el);
      let fits = window.innerHeight - base - offset - h >= TOP_CLEAR;
      const tall = window.innerWidth < ROOMY || offset + h > window.innerHeight * SHARE;
      if ((!fits || tall) && el.tagName === "DETAILS" && el.open && !folded.has(el) && !el.matches(":hover, :focus-within")) {
        folded.add(el);
        el.open = false;
        h = heightOf(el);
        fits = window.innerHeight - base - offset - h >= TOP_CLEAR;
      }
      el.style.right = "max(16px, env(safe-area-inset-right))";
      el.style.bottom = `calc(max(16px, env(safe-area-inset-bottom)) + var(--dock-clear, 0px) + ${Math.round(offset)}px)`;
      if (fits && el.dataset.dockOptional && tall) fits = false;
      el.style.visibility = fits ? "" : "hidden";
      reserve(el, fits);
      if (!fits) continue;
      offset += h + GAP;
    }
    const shape = items.filter((el) => partOf(el).hasAttribute("data-desk-reserve")).map((el) => `${el.className}:${Math.round(heightOf(el))}`).join("|");
    if (shape !== last) {
      last = shape;
      if (window.NuxivaDesk && window.NuxivaDesk.relayout) window.NuxivaDesk.relayout();
    }
  }

  function schedule() {
    if (queued) return;
    queued = true;
    requestAnimationFrame(arrange);
  }

  const sizes = new ResizeObserver(schedule);
  const watched = new WeakSet();
  function watch() {
    for (const el of document.querySelectorAll(SELECTOR)) {
      if (watched.has(el)) continue;
      watched.add(el);
      sizes.observe(el);
      el.addEventListener("transitionend", schedule);
      new MutationObserver(schedule).observe(el, { attributes: true, attributeFilter: ["hidden", "open", "class"] });
    }
    schedule();
  }

  new MutationObserver(watch).observe(document.body, { childList: true });
  window.addEventListener("resize", schedule, { passive: true });
  watch();
  window.NuxivaCornerDock = { arrange: schedule };
})();
