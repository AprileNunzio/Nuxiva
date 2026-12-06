(() => {
  const P = window.NuxivaPersonale;
  const SIZE = { min: "s", std: "m", max: "l" };
  const WIDTH = { min: 180, std: 300, max: 460 };
  const modes = new Map();
  let model = null, onModel = null;

  const protectedCard = (c) => c.inst.urgent || c.inst.essential || c.el.classList.contains("priority-overlay");

  const assign = (cards, side, ids) => {
    const byZone = Object.fromEntries(ids.map((z) => [z, []]));
    const hidden = [];
    for (const c of cards) {
      const ov = side.over[c.inst.id] || {};
      if (ov.h) { hidden.push(c); continue; }
      let zone = ov.z && byZone[ov.z] ? ov.z : P.store.zoneOf(side, c.inst.category);
      let entry = zone ? side.zones[zone].find((i) => i.c === c.inst.category) : null;
      if (!zone && protectedCard(c)) { zone = ids[0]; entry = { c: c.inst.category, m: "std" }; }
      if (!zone) { hidden.push(c); continue; }
      const mode = ov.m || (entry && entry.m) || "std";
      const rank = side.zones[zone].findIndex((i) => i.c === c.inst.category);
      byZone[zone].push({ c, mode, rank: rank < 0 ? 99 : rank });
    }
    for (const z of ids) byZone[z].sort((a, b) => (protectedCard(b.c) - protectedCard(a.c)) || a.rank - b.rank || (b.c.inst.priority || 0) - (a.c.inst.priority || 0));
    return { byZone, hidden };
  };

  const setMode = (c, mode) => {
    if (c._pm !== mode) { c._pm = mode; c.dirty = true; }
    c.el.dataset.mode = mode;
    c.el.className = c.el.className.replace(/\bsize-[a-z]+\b/g, "").trim() + ` size-${SIZE[mode]}`;
    modes.set(c.inst.key, mode);
  };
  const widthOf = (mode, zone, m) => {
    const w = m.mobile ? (mode === "min" ? (zone.w - m.G) / 2 : zone.w) : WIDTH[mode] * m.u;
    return Math.round(Math.max(Math.min(120 * m.u, zone.w), Math.min(w, zone.w)));
  };
  const pack = (zone, items, m, measure, place) => {
    const rows = [];
    let cur = { items: [], w: 0, h: 0 }, used = 0;
    for (const it of items) {
      const w = widthOf(it.mode, zone, m), h = measure(it.c, w);
      if (cur.items.length && cur.w + m.G + w > zone.w) { rows.push(cur); used += cur.h + m.G; cur = { items: [], w: 0, h: 0 }; }
      if (used + h > zone.h) { it.c.el.classList.add("hidden"); continue; }
      cur.items.push({ it, w, h });
      cur.w += (cur.items.length > 1 ? m.G : 0) + w;
      cur.h = Math.max(cur.h, h);
    }
    if (cur.items.length) rows.push(cur);
    let y = zone.y, count = 0;
    for (const r of rows) {
      let x = zone.align === "end" ? zone.x + zone.w - r.w : zone.align === "center" ? zone.x + (zone.w - r.w) / 2 : zone.x;
      for (const { it, w } of r.items) { place(it.c, x, y, w); x += w + m.G; count += 1; }
      y += r.h + m.G;
    }
    return count;
  };

  const layout = ({ cards, place, measure, finish, W, H }) => {
    const m = P.presets.metrics(W, H), side = model && model[m.mobile ? "mobile" : "desktop"];
    if (!side) return;
    const takeover = cards.find((c) => c.inst.takeover);
    const live = cards.filter((c) => c !== takeover);
    if (takeover) {
      live.forEach((c) => c.el.classList.add("hidden"));
      setMode(takeover, "max");
      let zone;
      if (m.mobile) { const top = Math.round(H * 0.36); place(takeover, m.M, top, W - 2 * m.M, m.BOTTOM - top); zone = { x: m.M, y: m.TOP - 20, w: W - 2 * m.M, h: top - m.TOP - 50 }; }
      else { const left = Math.round(W * 0.36); place(takeover, left, m.TOP, W - left - m.M, m.BOTTOM - m.TOP); zone = { x: m.M, y: m.TOP, w: left - m.M - m.G, h: m.BOTTOM - m.TOP - 60 }; }
      finish({ zone, band: null, hasNormal: false, hasTakeover: true, current: cards, W });
      return;
    }
    const geo = P.presets.rects(side.preset, W, H);
    const ids = Object.keys(geo.zones);
    const { byZone, hidden } = assign(live, side, ids);
    hidden.forEach((c) => { c.el.classList.add("hidden"); modes.delete(c.inst.key); });
    for (const z of ids) byZone[z].forEach((it) => setMode(it.c, it.mode));
    let shown = 0;
    for (const z of ids) shown += pack(geo.zones[z], byZone[z], m, measure, place);
    const s = geo.stage, zone = { x: s.x, y: s.y, w: s.w, h: s.h };
    if (Math.min(zone.w, zone.h) < Math.min(W, H) * 0.2) zone.voice = true;
    finish({ zone, band: { cx: s.x + s.w / 2, w: s.w }, hasNormal: shown > 0, hasTakeover: false, current: cards, W });
  };

  const start = () => {
    model = P.store.load();
    window.NuxivaDeskMode = Object.freeze({ level: (inst) => modes.get(inst.key) });
    onModel = () => { model = P.store.load(); window.NuxivaDesk.relayout(); };
    window.addEventListener("nuxiva-template-settings", onModel);
    window.NuxivaDesk.setLayout(layout);
  };
  const stop = () => {
    window.NuxivaDesk.setLayout(null);
    window.removeEventListener("nuxiva-template-settings", onModel);
    delete window.NuxivaDeskMode;
    for (const c of window.NuxivaDesk.cards()) {
      delete c.el.dataset.mode;
      c.el.className = c.el.className.replace(/\bsize-[a-z]+\b/g, "").trim() + ` size-${c.inst.size}`;
    }
    modes.clear();
    window.NuxivaDesk.relayout();
    model = onModel = null;
  };
  P.engine = { start, stop, layout };
})();
