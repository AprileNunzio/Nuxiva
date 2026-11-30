(() => {
  const STALE = 90, TICK = 30000, MAX_SOURCE = 48;
  const SOURCE = /^[\p{L}\p{N}][\p{L}\p{N} .,'&()/:+-]*$/u;
  const live = new Map();

  const source = (data, kit) => {
    const raw = data && typeof data === "object" ? kit.str(data.source, MAX_SOURCE) : "";
    return raw && SOURCE.test(raw) ? raw : "";
  };

  const staleness = (inst, now) => {
    const every = Number(inst.refresh), at = Number(inst.refreshed_at);
    if (!Number.isFinite(every) || every <= 0 || !Number.isFinite(at) || at <= 0) return 0;
    const age = now - at;
    return age > Math.max(STALE, every * 3) ? at : 0;
  };

  function node(card) {
    let el = card.el.querySelector(":scope > .wm");
    if (!el) {
      el = document.createElement("div");
      el.className = "wm";
      card.el.appendChild(el);
    }
    return el;
  }

  function paint(key) {
    const entry = live.get(key);
    if (!entry || !entry.card.el.isConnected) { live.delete(key); return; }
    const { card, ctx } = entry, now = Date.now() / 1000;
    const at = staleness(card.inst, now), from = source(card.inst.data, ctx);
    const parts = [];
    if (at) parts.push(ctx.tc("meta_stale", { when: ctx.ago(at) }));
    if (from) parts.push(ctx.tc("meta_source", { name: from }));
    const el = node(card);
    el.textContent = parts.filter(Boolean).join(" · ");
    el.hidden = !el.textContent;
    el.classList.toggle("stale", Boolean(at));
  }

  function apply(card, ctx) {
    if (!card || !card.inst || !ctx) return;
    const label = ctx.str(ctx.t("simple_title"), 60) || ctx.str(card.inst.name, 60);
    if (label) card.el.setAttribute("aria-label", label);
    live.set(card.inst.key, { card, ctx });
    paint(card.inst.key);
  }

  setInterval(() => { if (!document.hidden) [...live.keys()].forEach(paint); }, TICK);

  window.NuxivaDeskMeta = Object.freeze({ apply, forget: (key) => live.delete(key) });
})();
