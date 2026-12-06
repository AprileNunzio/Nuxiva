(() => {
  const P = window.NuxivaPersonale;
  const deviceOf = (W, H) => (W < 760 || (W < H && W < 1000) ? "mobile" : "desktop");
  const metrics = (W, H) => {
    const mobile = deviceOf(W, H) === "mobile";
    const u = W >= 2400 ? Math.min(3.4, W / 1920) : 1;
    const M = mobile ? 14 : Math.round(26 * u), G = Math.round(14 * u), TOP = mobile ? 110 : Math.round(124 * u), BOTTOM = H - (mobile ? 96 : Math.round(104 * u));
    return { mobile, u, M, G, TOP, BOTTOM, cw: W - 2 * M, ch: BOTTOM - TOP };
  };
  const box = (x, y, w, h, align = "start") => ({ x: Math.round(x), y: Math.round(y), w: Math.max(40, Math.round(w)), h: Math.max(40, Math.round(h)), align });
  const rects = (side, W, H) => {
    const m = metrics(W, H), { c, r } = side.grid;
    const cw = (m.cw - (c - 1) * m.G) / c, ch = (m.ch - (r - 1) * m.G) / r;
    const geo = { stage: null, zones: {} };
    for (const a of side.areas) {
      const align = a.x === 0 ? "start" : a.x + a.w >= c ? "end" : "center";
      const b = box(m.M + a.x * (cw + m.G), m.TOP + a.y * (ch + m.G), a.w * cw + (a.w - 1) * m.G, a.h * ch + (a.h - 1) * m.G, align);
      if (a.id === "core") geo.stage = b;
      else geo.zones[a.id] = b;
    }
    return geo;
  };
  P.presets = { rects, metrics, deviceOf };
})();
