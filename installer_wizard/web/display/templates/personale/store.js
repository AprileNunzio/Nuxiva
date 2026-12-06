(() => {
  const P = (window.NuxivaPersonale = window.NuxivaPersonale || {});
  const CATS = Object.freeze(["safety", "conversation", "personal", "home", "work", "media", "info", "system", "ambient"]);
  const MODES = Object.freeze(["min", "std", "max"]);
  const DEVICES = Object.freeze(["desktop", "mobile"]);
  const PRESETS = Object.freeze({ desktop: ["orbita", "griglia", "laterali", "pannello"], mobile: ["pila", "duo", "striscia"] });
  const ZONES = Object.freeze({
    orbita: ["left", "right", "top", "bottom"], griglia: ["c1", "c2", "c3"], laterali: ["left", "right", "bottom"], pannello: ["r1", "r2"],
    pila: ["a", "b"], duo: ["a", "b"], striscia: ["a", "b"],
  });
  const WID = /^[a-z0-9_]{1,48}$/;
  const e = (c, m = "std") => ({ c, m });

  const defaults = () => ({
    v: 1,
    desktop: { preset: "orbita", zones: { left: [e("home"), e("personal")], right: [e("info"), e("media"), e("work")], top: [e("safety"), e("conversation")], bottom: [e("system", "min"), e("ambient", "min")] }, over: {} },
    mobile: { preset: "pila", zones: { a: [e("safety"), e("home"), e("personal"), e("work"), e("info"), e("media"), e("conversation")], b: [e("system", "min"), e("ambient", "min")] }, over: {} },
  });

  const cleanSide = (dev, raw) => {
    const presets = PRESETS[dev];
    const preset = raw && presets.includes(raw.preset) ? raw.preset : presets[0];
    const ids = ZONES[preset];
    const zones = Object.fromEntries(ids.map((z) => [z, []]));
    const seen = new Set();
    const src = raw && typeof raw.zones === "object" && raw.zones ? raw.zones : {};
    for (const z of ids) {
      for (const it of Array.isArray(src[z]) ? src[z].slice(0, 12) : []) {
        if (!it || !CATS.includes(it.c) || seen.has(it.c)) continue;
        seen.add(it.c);
        zones[z].push({ c: it.c, m: MODES.includes(it.m) ? it.m : "std" });
      }
    }
    const over = {};
    const so = raw && typeof raw.over === "object" && raw.over ? raw.over : {};
    for (const id of Object.keys(so).slice(0, 400)) {
      const o = so[id];
      if (!WID.test(id) || !o || typeof o !== "object") continue;
      const out = {};
      if (MODES.includes(o.m)) out.m = o.m;
      if (o.h === true) out.h = true;
      if (typeof o.z === "string" && ids.includes(o.z)) out.z = o.z;
      if (Object.keys(out).length) over[id] = out;
    }
    return { preset, zones, over };
  };
  const clean = (raw) => ({ v: 1, desktop: cleanSide("desktop", raw && raw.desktop), mobile: cleanSide("mobile", raw && raw.mobile) });

  const load = () => {
    const raw = window.NuxivaTemplates && window.NuxivaTemplates.layout && window.NuxivaTemplates.layout();
    return raw ? clean(raw) : defaults();
  };
  const remap = (side, preset) => {
    const ids = ZONES[preset];
    const flat = Object.values(side.zones).flat();
    const zones = Object.fromEntries(ids.map((z) => [z, []]));
    flat.forEach((it, i) => zones[ids[i % ids.length]].push(it));
    return { preset, zones, over: Object.fromEntries(Object.entries(side.over).map(([k, v]) => [k, { ...v, z: undefined }])) };
  };
  const zoneOf = (side, cat) => Object.keys(side.zones).find((z) => side.zones[z].some((i) => i.c === cat)) || "";

  Object.assign(P, { CATS, MODES, DEVICES, PRESETS, ZONES, store: { load, defaults, clean, remap, zoneOf } });
})();
