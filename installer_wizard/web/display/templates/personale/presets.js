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

  const build = {
    orbita: (W, H, m) => {
      const side = Math.max(220, Math.min(380 * m.u, W * 0.22)), mid = W - 2 * (m.M + side + m.G), bh = m.ch * 0.2;
      return {
        stage: box(m.M + side + m.G, m.TOP + bh + m.G, mid, m.ch - 2 * bh - 2 * m.G),
        zones: { left: box(m.M, m.TOP, side, m.ch), right: box(W - m.M - side, m.TOP, side, m.ch, "end"), top: box(m.M + side + m.G, m.TOP, mid, bh, "center"), bottom: box(m.M + side + m.G, m.BOTTOM - bh, mid, bh, "center") },
      };
    },
    griglia: (W, H, m) => {
      const sh = m.ch * 0.26, col = (m.cw - 2 * m.G) / 3, y = m.TOP + sh + m.G;
      return { stage: box(W * 0.3, m.TOP - 20, W * 0.4, sh), zones: Object.fromEntries(["c1", "c2", "c3"].map((id, i) => [id, box(m.M + i * (col + m.G), y, col, m.BOTTOM - y)])) };
    },
    laterali: (W, H, m) => {
      const side = Math.max(240, W * 0.3), mid = W - 2 * (m.M + side + m.G), bh = m.ch * 0.22;
      return {
        stage: box(m.M + side + m.G, m.TOP, mid, m.ch - bh - m.G),
        zones: { left: box(m.M, m.TOP, side, m.ch), right: box(W - m.M - side, m.TOP, side, m.ch, "end"), bottom: box(m.M + side + m.G, m.BOTTOM - bh, mid, bh, "center") },
      };
    },
    pannello: (W, H, m) => {
      const sw = W * 0.38, rw = m.cw - sw - m.G, hh = (m.ch - m.G) / 2;
      return { stage: box(m.M, m.TOP, sw, m.ch), zones: { r1: box(m.M + sw + m.G, m.TOP, rw, hh), r2: box(m.M + sw + m.G, m.TOP + hh + m.G, rw, hh) } };
    },
    pila: (W, H, m) => {
      const sh = H * 0.28, y = m.TOP - 20 + sh + m.G, rest = m.BOTTOM - y;
      return { stage: box(m.M, m.TOP - 20, m.cw, sh), zones: { a: box(m.M, y, m.cw, rest * 0.74), b: box(m.M, y + rest * 0.74 + m.G, m.cw, rest * 0.26 - m.G) } };
    },
    duo: (W, H, m) => {
      const sh = H * 0.28, y = m.TOP - 20 + sh + m.G, col = (m.cw - m.G) / 2;
      return { stage: box(m.M, m.TOP - 20, m.cw, sh), zones: { a: box(m.M, y, col, m.BOTTOM - y), b: box(m.M + col + m.G, y, col, m.BOTTOM - y) } };
    },
    striscia: (W, H, m) => {
      const sh = H * 0.24, y = m.TOP - 20 + sh + m.G, bh = H * 0.13;
      return { stage: box(m.M, m.TOP - 20, m.cw, sh), zones: { a: box(m.M, y, m.cw, bh), b: box(m.M, y + bh + m.G, m.cw, m.BOTTOM - y - bh - m.G) } };
    },
  };
  const rects = (preset, W, H) => build[preset](W, H, metrics(W, H));
  P.presets = { rects, metrics, deviceOf, VIEW: { desktop: [1600, 900], mobile: [390, 844] } };
})();
