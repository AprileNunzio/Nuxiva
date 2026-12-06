(() => {
  const P = (window.NuxivaPersonale = window.NuxivaPersonale || {});
  const area = (id, x, y, w, h) => ({ id, x, y, w, h });
  const e = (c, m = "std") => ({ c, m });
  const defaults = () => ({
    v: 2,
    desktop: {
      grid: { c: 12, r: 8 },
      areas: [area("z1", 0, 0, 3, 8), area("z2", 9, 0, 3, 8), area("z3", 3, 0, 6, 2), area("z4", 3, 6, 6, 2), area("core", 3, 2, 6, 4)],
      zones: { z1: [e("home"), e("personal")], z2: [e("info"), e("media"), e("work")], z3: [e("safety"), e("conversation")], z4: [e("system", "min"), e("ambient", "min")] },
      over: {},
    },
    mobile: {
      grid: { c: 4, r: 10 },
      areas: [area("core", 0, 0, 4, 3), area("z1", 0, 3, 4, 5), area("z2", 0, 8, 4, 2)],
      zones: { z1: ["safety", "home", "personal", "work", "info", "media", "conversation"].map((c) => e(c)), z2: [e("system", "min"), e("ambient", "min")] },
      over: {},
    },
  });
  const int = (v) => Number.isInteger(v);
  const sideOk = (s) => s && s.grid && int(s.grid.c) && int(s.grid.r) && Array.isArray(s.areas) && s.areas.some((a) => a && a.id === "core")
    && s.areas.every((a) => a && int(a.x) && int(a.y) && int(a.w) && int(a.h)) && s.zones && typeof s.zones === "object" && s.over && typeof s.over === "object";
  const load = () => {
    const raw = window.NuxivaTemplates && window.NuxivaTemplates.layout && window.NuxivaTemplates.layout();
    const base = defaults();
    if (!raw || typeof raw !== "object") return base;
    return { v: 2, desktop: sideOk(raw.desktop) ? raw.desktop : base.desktop, mobile: sideOk(raw.mobile) ? raw.mobile : base.mobile };
  };
  const zoneOf = (side, cat) => Object.keys(side.zones).find((z) => side.zones[z].some((i) => i.c === cat)) || "";
  Object.assign(P, { store: { load, defaults, zoneOf } });
})();
