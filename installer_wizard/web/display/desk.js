(() => {
  const impls = {}, loading = {}, cards = new Map();
  let host = null, resizeObs = null, sightObs = null, lastList = [], allList = [], layoutRaf = 0, lastZone = "", screens = [];
  const hooks = { speak: () => {}, onStage: () => {}, screen: 0, satellite: false, quiet: false, clientId: "", sessionMode: "shared" };
  const EDGE = 28;
  const bodyOf = (el) => el.querySelector(":scope > .w-body");
  const simple = (card) => { if (window.NuxivaDeskSimple) window.NuxivaDeskSimple.apply(card, ctxFor(card.inst.id), scheduleLayout); if (window.NuxivaDeskMeta) window.NuxivaDeskMeta.apply(card, ctxFor(card.inst.id)); };
  const gov = (id, fn, el, mount) => (window.nuxivaGovernor ? window.nuxivaGovernor.measure(id, fn, el, mount) : fn());

  const { esc, lang, locale, plain, lines, pair, str, num, arr, pick, stamp, fmt, when, ago, copy } = window.NuxivaDeskKit;

  function postPos(id, x, y) {
    fetch("/api/desk/position", { method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify(y === null ? { id, clear: true } : { id, x, y }) }).catch(() => {});
  }
  const SIDES = { "-1": "left", 1: "right" }, FLY = { left: "fly-left", right: "fly-right", up: "fly-up", down: "fly-down" };
  function neighbor(dir) {
    const side = SIDES[dir] || dir, me = screens.find((s) => s.n === hooks.screen);
    if (!me || !FLY[side]) return null;
    if (me.neighbors) {
      const n = me.neighbors[side];
      return Number.isInteger(n) ? screens.find((s) => s.n === n) || null : null;
    }
    const step = side === "left" ? -1 : side === "right" ? 1 : 0;
    return step ? screens[screens.indexOf(me) + step] || null : null;
  }
  function moveTo(id, n, side) {
    const card = [...cards.values()].find((c) => c.inst.id === id);
    if (card?.inst.browser_only) return;
    if (card) card.el.classList.add(FLY[side] || (n > hooks.screen ? "fly-right" : "fly-left"));
    return fetch("/api/desk/screen", { method: "POST", headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ id, screen: n }) }).catch((err) => console.warn("Spostamento tra schermi non riuscito", err));
  }
  function sideAt(x, y, margin) {
    const W = window.innerWidth, H = window.innerHeight;
    if (x === null) return "";
    return x < margin ? "left" : x > W - margin ? "right" : y < margin ? "up" : y > H - margin ? "down" : "";
  }
  function edgeDrop(card, x, y) {
    const side = sideAt(x, y, EDGE), target = side && neighbor(side);
    if (!target) return false;
    moveTo(card.inst.id, target.n, side);
    return true;
  }
  function edgeHint(x, y) {
    const side = sideAt(x, y, EDGE * 3), b = document.body;
    [["l", "left"], ["r", "right"], ["u", "up"], ["d", "down"]]
      .forEach(([k, name]) => b.classList.toggle(`edge-${k}`, side === name && !!neighbor(name)));
  }
  function enableDrag(card) {
    const el = card.el;
    let sx, sy, ox, oy, moved;
    el.addEventListener("pointerdown", (e) => {
      if (e.button || card.inst.fullscreen || e.target.closest("button, input, select, textarea, a")) return;
      sx = e.clientX; sy = e.clientY; ox = card.x || 0; oy = card.y || 0; moved = false;
      try { el.setPointerCapture(e.pointerId); } catch (err) {}
      const move = (ev) => {
        const dx = ev.clientX - sx, dy = ev.clientY - sy;
        if (!moved && Math.hypot(dx, dy) < 6) return;
        moved = true; el.classList.add("dragging");
        card.x = ox + dx; card.y = oy + dy; el.style.translate = `${card.x}px ${card.y}px`;
        edgeHint(ev.clientX, ev.clientY);
      };
      const up = (ev) => {
        el.removeEventListener("pointermove", move); el.removeEventListener("pointerup", up);
        el.classList.remove("dragging");
        edgeHint(null, null);
        if (!moved) return;
        if (edgeDrop(card, ev.clientX, ev.clientY)) return;
        const W = window.innerWidth, H = window.innerHeight;
        const cx = (card.x + el.offsetWidth / 2) / W, cy = (card.y + el.offsetHeight / 2) / H;
        card.inst.pos = { x: cx, y: cy };
        postPos(card.inst.id, cx, cy);
        scheduleLayout();
      };
      el.addEventListener("pointermove", move); el.addEventListener("pointerup", up);
    });
    el.addEventListener("dblclick", () => {
      if (!card.inst.pos) return;
      card.inst.pos = null; postPos(card.inst.id, null, null); scheduleLayout();
    });
  }
  const mmss = (s) => `${Math.floor(s / 60)}:${String(Math.floor(s % 60)).padStart(2, "0")}`;
  const TONES = new Set(["cyan", "green", "blue", "violet", "amber", "red"]);
  const icon = (name) => (window.NuxivaIcons ? window.NuxivaIcons.icon(name) : "");
  const head = ({ icon: ic = "", label = "", title = "", chip = "", live = false, state = "" } = {}) =>
    `<div class="wk-head">${ic ? icon(ic) : ""}<span class="wk-k">${esc(label)}</span>${title !== "" && title != null ? `<span class="wk-n">${esc(title)}</span>` : ""}`
    + `${chip !== "" && chip != null ? `<span class="wk-chip${live ? " live" : ""}${state ? ` ${esc(state)}` : ""}">${esc(chip)}</span>` : ""}</div>`;
  const pct = (v) => Math.max(0, Math.min(100, Number(v) || 0));
  const bar = (v, state = "") => `<span class="wk-bar${state ? ` ${esc(state)}` : ""}"><i style="width:${pct(v)}%"></i></span>`;
  const ring = (v, text = "", sub = "") => {
    const c = 2 * Math.PI * 42, arc = c * 0.75;
    return `<span class="wk-ring"><svg viewBox="0 0 96 96" aria-hidden="true"><circle class="track" cx="48" cy="48" r="42" stroke-dasharray="${arc} ${c}"/>`
      + `<circle class="value" cx="48" cy="48" r="42" stroke-dasharray="${(arc * pct(v)) / 100} ${c}"/></svg><b><span>${esc(text)}${sub ? `<small>${esc(sub)}</small>` : ""}</span></b></span>`;
  };
  const detail = (obj) => (obj && typeof obj === "object" ? ` data-detail="${esc(JSON.stringify(obj).slice(0, 8000))}"` : "");
  const empty = (text) => `<div class="wk-empty">${esc(text)}</div>`;
  const resting = (el) => document.hidden || Boolean(el && el.closest(".widget.hidden, .widget.far"));
  const ctx = { esc, mmss, resting, icon, head, bar, ring, pct, detail, plain, lines, pair, empty, str, num, arr, pick, stamp, fmt, when, ago, copy, locale, lang, speak: (t) => hooks.speak(t), now: () => (window.NuxivaClock ? window.NuxivaClock.now() : Date.now() / 1000) };
  const i18n = () => window.NuxivaScopedI18n;
  const scopeOf = (id) => `widgets/${id}`;
  const COMMON = scopeOf("common");
  const word = (scope, key, params) => (i18n() ? i18n().t(scope, key, params) : "");
  const contexts = new Map();
  function ctxFor(id) {
    if (!contexts.has(id)) {
      const t = (key, params) => word(scopeOf(id), key, params);
      const tc = (key, params) => word(COMMON, key, params);
      const count = (key, n) => t(n === 1 ? `${key}_one` : `${key}_other`, { n });
      const metrics = (content) => {
        const rows = lines(content, 10);
        if (!rows.length) return empty(tc("waiting"));
        const pairs = rows.map((l) => pair(l, 32));
        if (!pairs.every(Boolean)) return `<p class="wk-text">${rows.map(esc).join("<br>")}</p>`;
        const [first, ...rest] = pairs;
        const hero = first[2].length <= 14;
        const items = hero ? rest : pairs;
        const pc = first[2].match(/(\d+(?:[.,]\d+)?)\s*%/);
        const level = pc ? Number(pc[1].replace(",", ".")) : null;
        return `${hero ? `<div class="wk-hero"><span class="wk-num sm">${esc(first[2])}</span><span class="wk-sub">${esc(first[1])}</span></div>${level === null ? "" : bar(level, level >= 90 ? "bad" : level >= 75 ? "warn" : "")}` : ""}
          ${items.length ? `<dl class="wk-kv">${items.map((p) => `<dt>${esc(p[1])}</dt><dd class="mono">${esc(p[2])}</dd>`).join("")}</dl>` : ""}`;
      };
      contexts.set(id, Object.freeze({ ...ctx, t, tc, count, metrics }));
    }
    return contexts.get(id);
  }
  async function preload(id) {
    if (!i18n()) return;
    try { await Promise.all([i18n().preload(scopeOf(id)), i18n().preload(COMMON)]); } catch (err) { console.warn(`widget ${id}: traduzioni non caricate`, err); }
  }
  document.addEventListener("nuxiva-translated", () => {
    setTimeout(async () => {
      for (const card of cards.values()) {
        await preload(card.inst.id);
        try { gov(card.inst.id, () => card.impl.render(bodyOf(card.el), card.inst.data, ctxFor(card.inst.id)), card.el, false); simple(card); } catch (err) { console.warn(`widget ${card.inst.id}:`, err); }
      }
    }, 0);
  });

  function load(inst) {
    const key = `${inst.id}@${inst.rev}`;
    if (impls[inst.id] && impls[inst.id].rev === inst.rev) return Promise.resolve(impls[inst.id]);
    if (loading[key]) return loading[key];
    if (inst.css && !document.querySelector(`link[data-widget="${inst.id}"][data-rev="${inst.rev}"]`)) {
      const l = document.createElement("link");
      l.rel = "stylesheet"; l.href = `/widgets/${inst.id}/widget.css?r=${inst.rev}`; l.dataset.widget = inst.id; l.dataset.rev = inst.rev;
      document.head.appendChild(l);
    }
    const words = preload(inst.id);
    loading[key] = new Promise((ok, ko) => {
      const s = document.createElement("script");
      s.src = `/widgets/${inst.id}/widget.js?r=${inst.rev}`;
      s.onload = () => (impls[inst.id] ? (impls[inst.id].rev = inst.rev, words.then(() => ok(impls[inst.id]))) : ko(new Error(`widget ${inst.id} non registrato`)));
      s.onerror = () => ko(new Error(`widget ${inst.id} non caricato`));
      document.head.appendChild(s);
    });
    return loading[key];
  }

  async function draw(inst) {
    let card = cards.get(inst.key);
    const sig = JSON.stringify(inst.data);
    if (card && card.sig === sig && card.rev === inst.rev) {
      card.inst = inst;
      if (window.NuxivaDeskMeta) window.NuxivaDeskMeta.apply(card, ctxFor(inst.id));
      return card;
    }
    let impl;
    try { impl = await load(inst); } catch (err) { console.warn(err); return null; }
    card = cards.get(inst.key);
    if (!card || card.rev !== inst.rev) {
      if (card) remove(inst.key, true);
      const el = document.createElement("section");
      el.className = `widget size-${inst.size} w-${inst.id} tone-${TONES.has(inst.tone) ? inst.tone : "cyan"}${inst.essential ? " essential" : ""}${inst.urgent ? " urgent" : ""}${inst.takeover ? " takeover" : ""}${inst.immersive ? " immersive" : ""}${inst.chrome === false ? " frameless" : ""} hidden`;
      el.dataset.key = inst.key;
      if (inst.browser_only) el.dataset.browserOnly = "true";
      el.innerHTML = '<div class="w-body"></div>';
      card = { el, sig, rev: inst.rev, impl, inst, placed: false, dirty: true };
      el._card = card;
      cards.set(inst.key, card);
      host.appendChild(el);
      if (!inst.browser_only) enableDrag(card);
      if (resizeObs) resizeObs.observe(el);
      if (sightObs) sightObs.observe(el);
      try { gov(inst.id, () => impl.render(bodyOf(el), inst.data, ctxFor(inst.id)), el, true); simple(card); } catch (err) { console.warn(`widget ${inst.id}:`, err); }
      if ((inst.takeover || (inst.data && inst.data.announce)) && inst.data && inst.data.speak) ctx.speak(inst.data.speak);
    } else {
      card.sig = sig; card.inst = inst;
      if ((card.placed && card.el.classList.contains("hidden")) || card.el.classList.contains("far")) card.stale = true;
      else refresh(card);
    }
    return card;
  }
  function refresh(card) {
    const { impl, inst } = card;
    card.stale = false; card.dirty = true;
    try { gov(inst.id, () => (impl.update || impl.render)(bodyOf(card.el), inst.data, ctxFor(inst.id)), card.el, false); simple(card); } catch (err) { console.warn(`widget ${inst.id}:`, err); }
  }

  function remove(key, now) {
    const card = cards.get(key);
    if (!card) return;
    cards.delete(key);
    if (sightObs) sightObs.unobserve(card.el);
    if (window.NuxivaDeskSimple) window.NuxivaDeskSimple.forget(key);
    if (window.NuxivaDeskMeta) window.NuxivaDeskMeta.forget(key);
    try { card.impl.destroy && card.impl.destroy(bodyOf(card.el)); } catch (err) { console.warn(`widget ${card.inst.id} destroy:`, err); }
    if (window.NuxivaDisplay && window.NuxivaDisplay.presence === "mini" && document.body.dataset.nucleus !== "ambient_stream") {
      const hasFull = [...cards.values()].some((c) => c.inst && c.inst.fullscreen);
      if (!hasFull) window.NuxivaDisplay.setPresence("normal");
    }
    if (now) { card.el.remove(); return; }
    card.el.classList.add("leave");
    setTimeout(() => card.el.remove(), 450);
  }

  const place = (card, x, y, w, h) => {
    const s = card.el.style;
    card.x = Math.round(x); card.y = Math.round(y); card.w = Math.round(w); card.mh = card.hs ? card.hs.get(card.w) : 0;
    if (!card.placed) { s.transition = "none"; s.translate = `${card.x}px ${card.y}px`; getComputedStyle(card.el).translate; s.transition = ""; }
    s.translate = `${card.x}px ${card.y}px`; s.width = `${Math.round(w)}px`;
    s.height = h ? `${Math.round(h)}px` : "";
    card.el.classList.remove("hidden");
    if (card.stale) refresh(card);
    if (!card.placed) {
      card.placed = true;
      card.el.classList.add("enter");
      card.el.addEventListener("animationend", () => card.el.classList.remove("enter"), { once: true });
    }
  };
  function covers(cards, W, H) {
    const r = Math.min(W, H) * 0.36, cx = W / 2, cy = H * 0.46;
    return cards.some((c) => {
      if (c.el.classList.contains("hidden")) return false;
      const x0 = c.x || 0, y0 = c.y || 0, x1 = x0 + (c.w || 0), y1 = y0 + (c.mh || 0);
      const nx = Math.max(x0, Math.min(cx, x1)), ny = Math.max(y0, Math.min(cy, y1));
      return (nx - cx) ** 2 + (ny - cy) ** 2 < r * r;
    });
  }
  const { hits, clearSpot, PIN_GAP } = window.NuxivaDeskGrid;
  const VOICE_ONLY = 0.2;
  const CAPTION_ROOM = 84;
  const CAPTION_DROP = 58;
  const measure = (card, w) => measureAll([card], w).get(card);
  function measureAll(list, w) {
    const width = Math.round(w);
    for (const c of list) if (c.dirty !== false || !c.hs) { c.hs = new Map(); c.dirty = false; }
    const dirty = list.filter((c) => !c.hs.has(width));
    const priors = dirty.map((c) => {
      const s = c.el.style, prior = s.transition;
      s.transition = "none";
      s.width = `${width}px`; s.height = "";
      return prior;
    });
    dirty.forEach((c) => c.hs.set(width, c.el.offsetHeight));
    dirty.forEach((c, i) => { c.el.style.transition = priors[i]; });
    return new Map(list.map((c) => [c, c.hs.get(width)]));
  }
  function miniZone() {
    const A = window.NuxivaAvatar, D = window.NuxivaDisplay;
    if (!A || !A.miniSpot || document.body.matches(".desk-whiteboard") || !(document.body.matches(".presence-mini, .desk-full") || (D && D.presence === "mini"))) return [];
    const m = A.miniSpot(window.innerWidth, window.innerHeight);
    return [{ x: m.x - m.r, y: m.y - m.r, w: 2 * m.r, h: 2 * m.r }];
  }
  const reserved = () => (document.body.matches(".desk-full, .desk-whiteboard") ? [] : [...document.querySelectorAll("[data-desk-reserve]:not([hidden])")])
    .filter((el) => getComputedStyle(el).display !== "none")
    .map((el) => el.getBoundingClientRect())
    .filter((r) => r.width > 0 && r.height > 0)
    .map((r) => ({ x: r.left, y: r.top, w: r.width, h: r.height }))
    .concat(miniZone());

  function layoutFullscreen(ordered) {
    const full = ordered.find((c) => c.inst.fullscreen);
    ordered.forEach((c) => { c.el.classList.toggle("fullscreen", c === full); c.el.classList.remove("priority-overlay"); });
    document.body.classList.toggle("desk-full", !!full);
    document.body.classList.toggle("desk-immersive", !!(full && full.inst.immersive));
    document.body.dataset.deskFullscreen = full ? full.inst.id : "";
    document.body.classList.toggle("desk-whiteboard", ordered.some((c) => c.inst.id === "lavagna"));
    if (!full) {
      if (window.NuxivaDisplay && window.NuxivaDisplay.presence === "mini" && document.body.dataset.nucleus !== "ambient_stream") {
        window.NuxivaDisplay.setPresence("normal");
      }
      return false;
    }
    const isPriority = (card) => card.inst.urgent || card.inst.essential || (card.inst.priority && card.inst.priority >= 80);
    full.el.classList.remove("pinned");
    place(full, 0, 0, window.innerWidth, window.innerHeight);
    const W = window.innerWidth, H = window.innerHeight;
    const pw = Math.max(220, Math.min(320, W * 0.22));
    const column = { x: W - pw - 24, y: 0, w: pw, h: H };
    let py = reserved().filter((r) => hits(r, column)).reduce((y, r) => Math.max(y, r.y + r.h + PIN_GAP), 110);
    for (const c of ordered) {
      if (c === full) continue;
      if (!isPriority(c)) {
        c.el.classList.add("hidden");
        continue;
      }
      const ph = measure(c, pw);
      if (py + ph > H - 80) {
        c.el.classList.add("hidden");
        continue;
      }
      place(c, W - pw - 24, py, pw);
      c.el.classList.remove("hidden");
      c.el.classList.add("priority-overlay");
      py += ph + 14;
    }
    hooks.onStage(null);
    return true;
  }
  function clipAbove(z, rects, gap) {
    let bottom = z.y + z.h;
    for (const r of rects) {
      if (r.x < z.x + z.w && r.x + r.w > z.x && r.y > z.y + 40 && r.y < bottom + CAPTION_DROP) bottom = Math.min(bottom, r.y - gap - CAPTION_DROP);
    }
    return { ...z, h: Math.max(0, bottom - z.y) };
  }
  const steady = (c) => c.inst.urgent || c.inst.essential || (c.inst.priority || 0) >= 80;
  function layout() {
    const current = lastList.map((i) => cards.get(i.key)).filter(Boolean);
    if (window.NuxivaDeskDensity) window.NuxivaDeskDensity.apply(current, window.innerWidth);
    if (layoutFullscreen(current)) return;
    if (hooks.layout) { hooks.layout({ cards: current, place, measure, finish: finishLayout, W: window.innerWidth, H: window.innerHeight, reserved }); return; }
    const W = window.innerWidth, H = window.innerHeight;
    const M = W < 700 ? 14 : 26, GAP = 14, TOP = W < 700 ? 110 : 124, BOTTOM = H - (W < 700 ? 96 : 104);
    const ordered = lastList.map((i) => cards.get(i.key)).filter(Boolean);
    const takeover = ordered.find((c) => c.inst.takeover);
    const pinned = ordered.filter((c) => c.inst.pos && !c.inst.takeover);
    const normal = ordered.filter((c) => !c.inst.takeover && !c.inst.pos);
    const portrait = W < H || W < 760;
    let zone = null, band = null;
    ordered.forEach((c) => c.el.classList.remove("pinned"));

    const fixed = reserved();
    const blocked = [];
    const radius = Math.min(W, H) * 0.34;
    const keepOut = portrait || takeover ? [] : [{ x: W / 2 - radius, y: H * 0.46 - radius, w: 2 * radius, h: 2 * radius }];
    for (const c of pinned) {
      if (takeover) { c.el.classList.add("hidden"); continue; }
      const w = Math.max(240, Math.min(400, W * 0.26));
      const h = measure(c, w);
      const x = Math.max(M, Math.min(W - M - w, c.inst.pos.x * W - w / 2));
      const y = Math.max(TOP, Math.min(BOTTOM - h, c.inst.pos.y * H - h / 2));
      const spot = clearSpot({ x, y, w, h }, blocked.concat(keepOut, fixed), { x0: M, y0: TOP, x1: W - M, y1: BOTTOM });
      if (!spot) { c.el.classList.add("hidden"); continue; }
      place(c, spot.x, spot.y, w);
      blocked.push({ x: spot.x, y: spot.y, w, h });
      c.el.classList.add("pinned");
    }

    if (takeover) {
      normal.forEach((c) => c.el.classList.add("hidden"));
      if (portrait) {
        const top = Math.round(H * 0.36);
        place(takeover, M, top, W - 2 * M, BOTTOM - top);
        zone = { x: M, y: TOP - 20, w: W - 2 * M, h: top - TOP - 50 };
      } else {
        const left = Math.round(W * 0.36);
        place(takeover, left, TOP, W - left - M, BOTTOM - TOP);
        zone = { x: M, y: TOP, w: left - M - GAP, h: BOTTOM - TOP - 60 };
      }
    } else if (normal.length && portrait) {
      const avatarH = Math.round(H * 0.36) - CAPTION_ROOM;
      const portTop = TOP + avatarH + GAP + CAPTION_ROOM;
      const lowReserve = fixed.filter((r) => r.y > H / 2).reduce((y, r) => Math.min(y, r.y - GAP), BOTTOM);
      const portBottom = Math.min(BOTTOM, lowReserve);
      const cols = Math.max(1, W >= 560 ? 2 : 1), colW = Math.floor((W - 2 * M - GAP * (cols - 1)) / cols);
      const colTops = Array(cols).fill(portTop);
      const heights = measureAll(normal, colW);
      const portOrder = window.NuxivaDeskGrid.rotate(normal, 0, steady);
      normal.forEach((c) => c.el.classList.add("hidden"));
      for (const c of portOrder) {
        let chosen = 0;
        for (let i = 1; i < cols; i++) { if (colTops[i] < colTops[chosen]) chosen = i; }
        const w = colW, h = heights.get(c), x = M + chosen * (colW + GAP), y = colTops[chosen];
        if (y + h > portBottom) continue;
        place(c, x, y, w);
        colTops[chosen] = y + h + GAP;
        blocked.push({ x, y, w, h });
      }
      zone = { x: M, y: TOP - 20, w: W - 2 * M, h: Math.max(160, avatarH) };
    } else if (normal.length) {
      const availW = W - 2 * M;
      const order = window.NuxivaDeskGrid.rotate(normal, 0, steady);
      normal.forEach((c) => c.el.classList.add("hidden"));
      const packed = window.NuxivaDeskGrid.pack({ order, W, M, GAP, top: TOP, bottom: BOTTOM, obstacles: blocked.concat(fixed), measureAll });
      for (const s of packed.spots) { place(s.card, s.x, s.y, s.w); blocked.push({ x: s.x, y: s.y, w: s.w, h: s.h }); }
      const sides = blocked.concat(fixed.filter((r) => r.y < BOTTOM && r.y + r.h > TOP));
      const leftBlocked = sides.filter((b) => b.x + b.w / 2 < W / 2);
      const rightBlocked = sides.filter((b) => b.x + b.w / 2 >= W / 2);
      const leftEdge = leftBlocked.length ? Math.max(...leftBlocked.map((b) => b.x + b.w)) : M;
      const rightEdge = rightBlocked.length ? Math.min(...rightBlocked.map((b) => b.x)) : W - M;
      const freeW = rightEdge - leftEdge - 2 * GAP;
      band = { cx: leftEdge + GAP + Math.max(0, freeW) / 2, w: Math.max(140, freeW) };
      if (freeW < availW * 0.58 || covers(normal.concat(pinned), W, H)) {
        const narrow = freeW < Math.min(W, H) * VOICE_ONLY;
        zone = { x: leftEdge + GAP, y: TOP - 20, w: narrow ? Math.max(0, freeW) : Math.max(160, freeW), h: BOTTOM - TOP + 20, voice: narrow };
      } else {
        zone = null;
      }
    }

    if (!portrait && !takeover && zone && !covers(normal.concat(pinned), W, H)) zone = null;
    if (zone) zone = clipAbove(zone, fixed, GAP);
    if (zone && Math.min(zone.w, zone.h) < Math.min(W, H) * VOICE_ONLY) zone = { ...zone, voice: true };
    finishLayout({ zone, band, hasNormal: normal.length > 0, hasTakeover: !!takeover, current, W });
  }
  function finishLayout({ zone, band, hasNormal, hasTakeover, current, W }) {
    const rootStyle = document.documentElement.style;
    if (band) { rootStyle.setProperty("--cap-x", `${Math.round(band.cx)}px`); rootStyle.setProperty("--cap-w", `${Math.round(band.w)}px`); }
    else { rootStyle.removeProperty("--cap-x"); rootStyle.removeProperty("--cap-w"); }
    document.body.classList.toggle("desk-has", hasNormal || hasTakeover);
    document.body.classList.toggle("desk-alert", hasTakeover);
    const stage = zone ? { ...zone, cx: zone.x + zone.w / 2, cy: zone.y + zone.h / 2 } : null;
    const sig = JSON.stringify(stage); if (sig !== lastZone) { lastZone = sig; hooks.onStage(stage); }
    if (window.NuxivaDeskDensity) { window.NuxivaDeskDensity.apply(current, W); if (current.some((c) => c.dirty)) scheduleLayout(); }
    if (window.NuxivaDeskGuard) window.NuxivaDeskGuard.after(current, scheduleLayout);
  }
  function resized(entries) {
    let changed = false;
    for (const e of entries) {
      const card = e.target._card;
      const known = card && card.hs && card.hs.get(Math.round(e.borderBoxSize?.[0]?.inlineSize ?? e.target.offsetWidth));
      if (known === undefined) continue;
      const h = Math.round(e.borderBoxSize?.[0]?.blockSize ?? e.target.offsetHeight);
      if (card.el.style.height || h === known) continue;
      card.dirty = true; changed = true;
    }
    if (changed) scheduleLayout();
  }
  function sight(entries) {
    for (const e of entries) {
      const card = e.target._card;
      if (!card) continue;
      card.el.classList.toggle("far", !e.isIntersecting);
      if (e.isIntersecting && card.stale && !card.el.classList.contains("hidden")) refresh(card);
    }
  }
  const scheduleLayout = () => { cancelAnimationFrame(layoutRaf); layoutRaf = requestAnimationFrame(layout); };

  const LOCAL = ["127.0.0.1", "localhost", "::1", "[::1]"].includes(location.hostname);
  const mine = (i) => {
    const mode = (window.NuxivaDisplay && window.NuxivaDisplay.state && window.NuxivaDisplay.state.display_settings && window.NuxivaDisplay.state.display_settings.session_mode) || hooks.sessionMode || "shared";
    if (mode === "isolated" && i.client_id) return i.client_id === hooks.clientId;
    if (mode === "shared" && !hooks.satellite && !LOCAL && hooks.screen === 0) return true;
    return i.screen === -1 || (i.screen == null ? hooks.screen === 0 : i.screen === hooks.screen);
  };
  let veto = () => false;
  const setVeto = (fn) => { veto = typeof fn === "function" ? fn : () => false; render(allList); };

  async function render(list) {
    allList = list || [];
    const mineNow = allList.filter((i) => mine(i) && !veto(i));
    lastList = window.nuxivaGovernor ? window.nuxivaGovernor.limit(mineNow) : mineNow;
    document.body.classList.toggle("desk-whiteboard", lastList.some((i) => i.id === "lavagna"));
    if (!host) return;
    const live = new Set(lastList.map((i) => i.key));
    [...cards.keys()].filter((k) => !live.has(k)).forEach((k) => remove(k));
    for (const inst of lastList) await draw(inst);
    if (window.NuxivaShutter && typeof window.NuxivaShutter.syncCards === "function") window.NuxivaShutter.syncCards();
    scheduleLayout();
  }
  function hello() {
    fetch("/api/desk/hello", { method: "POST", headers: { "Content-Type": "application/json", "X-Nuxiva-Client": hooks.clientId || "" },
      body: JSON.stringify({ screen: hooks.screen, x: hooks.x || 0, w: window.innerWidth, h: window.innerHeight,
        local: ["127.0.0.1", "localhost"].includes(location.hostname), ear: window.nuxivaEar ? `${window.nuxivaEar.state} ${window.nuxivaEar.link}` : "",
        perf: window.nuxivaPerf ? window.nuxivaPerf.text : "", client: hooks.clientId || "", capacity: window.nuxivaGovernor ? window.nuxivaGovernor.capacity : 0,
        surface: window.NuxivaSurface ? window.NuxivaSurface.describe() : null }) }).catch(() => {});
  }

  function mount(container, options = {}) {
    host = container;
    Object.assign(hooks, options);
    if (!hooks.quiet) { hello(); setInterval(hello, 10000); }
    ["l", "r", "u", "d"].forEach((side) => { const g = document.createElement("div"); g.className = `edge-glow ${side}`; document.body.appendChild(g); });
    window.addEventListener("resize", scheduleLayout);
    window.addEventListener("nuxiva-policy", () => { render(allList); if (!hooks.quiet) hello(); });
    if (window.ResizeObserver) resizeObs = new ResizeObserver(resized);
    if (window.IntersectionObserver) sightObs = new IntersectionObserver(sight, { root: host, rootMargin: "25% 0px" });
    render(allList);
  }

  window.NuxivaDesk = {
    register(id, impl) { impls[id] = impl; },
    ctx,
    implOf: (id) => impls[id] || null,
    mount, render, relayout: scheduleLayout, moveTo, neighbor, setVeto,
    setLayout(fn) { hooks.layout = typeof fn === "function" ? fn : null; lastZone = ""; scheduleLayout(); },
    setScreens(list) { screens = list || []; document.body.classList.toggle("multi-screen", screens.length > 1); },
    cardAt(x, y) {
      const el = document.elementFromPoint(x, y), sec = el && el.closest(".desk > .widget");
      return sec ? cards.get(sec.dataset.key) || null : null;
    },
    get screen() { return hooks.screen; },
    get active() { return lastList; },
    get all() { return allList; },
    get candidates() { return allList.filter(mine); },
    cards: () => [...cards.values()].map((c) => ({ key: c.inst.key, id: c.inst.id, el: c.el, impl: c.impl, inst: c.inst })),
  };
})();
