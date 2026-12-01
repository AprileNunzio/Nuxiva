(() => {
  const DEVICE_KEY = "nuxiva-device", ROOM_KEY = "nuxiva-widget-room";
  const ROOM_MAX = 400, SMOOTH_P95 = 20, ROUGH_P95 = 34, ADAPT_EVERY = 10000;
  const ID_OK = /^[A-Za-z0-9_-]{6,40}$/;
  const REPORT_EVERY = 30000, POLICY_EVERY = 120000;
  const STOP = Symbol("stop");
  const st = { policy: null, tier: "full", costs: {}, seen: {}, spent: 0, applied: false, reportFails: 0, room: 0, wanted: 0, kept: 0 };

  const randomId = () => Array.from(crypto.getRandomValues(new Uint8Array(12)), (b) => b.toString(16).padStart(2, "0")).join("");
  function deviceId() {
    try {
      let v = localStorage.getItem(DEVICE_KEY);
      if (!ID_OK.test(v || "")) { v = randomId(); localStorage.setItem(DEVICE_KEY, v); }
      return v;
    } catch (err) { return randomId(); }
  }
  const DEVICE = deviceId();
  try { st.room = Math.max(0, Math.min(ROOM_MAX, Number(localStorage.getItem(ROOM_KEY)) || 0)); } catch (err) { st.room = 0; }

  function setTier(tier) {
    if (tier === st.tier && st.applied) return;
    st.tier = tier;
    st.applied = true;
    document.body.classList.toggle("tier-reduced", tier === "reduced");
    document.body.classList.toggle("tier-minimal", tier === "minimal");
    if (window.nuxivaPerf) {
      if (tier !== "full") window.nuxivaPerf.lite(`governatore: ${tier}`);
      else if (window.nuxivaPerf.relax) window.nuxivaPerf.relax();
    }
    window.dispatchEvent(new CustomEvent("nuxiva-tier", { detail: tier }));
  }

  function adopt(policy) {
    const before = st.policy;
    st.policy = policy;
    setTier(policy.enabled ? policy.tier : "full");
    if (!before || before.max_active !== policy.max_active || before.max_ambient !== policy.max_ambient || before.budget !== policy.budget) {
      window.dispatchEvent(new CustomEvent("nuxiva-policy", { detail: policy }));
    }
  }

  async function pull() {
    try {
      const r = await fetch(`/api/governor/policy?device=${DEVICE}`, { cache: "no-store" });
      if (r.ok) adopt(await r.json());
    } catch (err) { console.warn("Politica delle risorse non letta", err); }
  }

  const GPU = window.nuxivaGpu ? window.nuxivaGpu.info : { renderer: "", device_memory: 0, cores: 0, max_texture: 0, pixels: 0, webgpu: false };

  function weightOf(i) {
    const declared = Number(i.weight) || 2;
    const c = st.seen[String(i.id)];
    return declared + (c ? Math.min(3, c / 8) : 0);
  }

  const slotsFor = (p) => Math.min(ROOM_MAX, Math.max(1, p.max_active) + st.room);

  function limit(list) {
    const p = st.policy;
    if (list.length && list.every((i) => i.planned)) {
      st.kept = list.length;
      st.wanted = p && p.enabled && list.length >= slotsFor(p) ? list.length + 1 : list.length;
      return list;
    }
    if (!p || !p.enabled) return list;
    const forced = (i) => i.takeover || i.intent || i.pos || i.urgent;
    const must = list.filter(forced);
    const rest = list.filter((i) => !forced(i)).sort((a, b) => (b.priority || 0) - (a.priority || 0));
    const base = Math.max(1, p.max_active), slots = slotsFor(p);
    const budget = (Number(p.budget) || Infinity) * (slots / base);
    let spent = must.reduce((sum, i) => sum + weightOf(i), 0);
    const keep = new Set(must);
    for (const i of rest) {
      if (keep.size >= slots) break;
      const w = weightOf(i);
      if (spent + w > budget && keep.size > 0) continue;
      keep.add(i);
      spent += w;
    }
    st.spent = Math.round(spent * 10) / 10;
    st.wanted = list.length; st.kept = keep.size;
    return list.filter((i) => keep.has(i));
  }

  function cost(id, ms, nodes = 0, mount = false) {
    const key = String(id).toLowerCase().replace(/[^a-z0-9_-]/g, "-").slice(0, 40) || "x";
    const c = st.costs[key] || (st.costs[key] = { id: key, ms: 0, mounts: 0, nodes: 0 });
    c.ms += ms;
    if (mount) c.mounts++;
    if (nodes) c.nodes = Math.max(c.nodes, nodes);
  }

  function measure(id, fn, el, mount = false) {
    const t0 = performance.now();
    try { return fn(); } finally {
      cost(id, performance.now() - t0, el ? el.getElementsByTagName("*").length : 0, mount);
    }
  }

  function frameGap(kind) {
    if (window.NuxivaResources && window.NuxivaResources.covered && kind === "ambient") return Infinity;
    const base = kind === "ambient" ? 33 : 16;
    if (st.tier === "minimal") return kind === "ambient" ? Infinity : 66;
    return st.tier === "reduced" ? base * 2 : base;
  }

  function poll(name, fn, ms, max = ms * 8) {
    let timer = 0, delay = ms, stopped = false;
    const slow = () => (st.tier === "minimal" ? 4 : st.tier === "reduced" ? 2 : 1);
    const next = () => { if (!stopped) timer = setTimeout(run, Math.min(max, delay) * slow()); };
    const run = async () => {
      if (stopped) return;
      if (document.hidden) { next(); return; }
      const t0 = performance.now();
      try {
        const out = await fn();
        if (out === STOP) { stopped = true; return; }
        delay = ms;
      } catch (err) { delay = Math.min(max, delay * 2); }
      cost(`poll-${name}`, performance.now() - t0);
      next();
    };
    next();
    return () => { stopped = true; clearTimeout(timer); };
  }

  async function report() {
    const p = st.policy;
    if (!p || !p.report || document.hidden || st.reportFails > 5) return;
    const perf = (window.nuxivaPerf && window.nuxivaPerf.stats) || { fps: 0, p95: 0, longMs: 0 };
    const widgets = Object.values(st.costs).sort((a, b) => b.ms - a.ms).slice(0, 30)
      .map((c) => ({ id: c.id, ms: Math.round(c.ms), mounts: c.mounts, nodes: c.nodes }));
    for (const c of widgets) if (c.mounts || c.nodes) st.seen[c.id] = c.ms / Math.max(1, c.mounts || 1);
    st.costs = {};
    const active = window.NuxivaDesk ? window.NuxivaDesk.active.length : 0;
    try {
      const r = await fetch("/api/governor/report", { method: "POST", headers: { "Content-Type": "application/json" },
        body: JSON.stringify({ device: DEVICE, fps: perf.fps, p95: perf.p95, longtask_ms: perf.longMs, active, visible: true, widgets, gpu: GPU }) });
      if (!r.ok) { st.reportFails++; return; }
      st.reportFails = 0;
      adopt(await r.json());
    } catch (err) { st.reportFails++; }
  }

  function adapt() {
    const p = st.policy, perf = window.nuxivaPerf && window.nuxivaPerf.stats;
    if (!p || !p.enabled || !perf || !perf.fps || document.hidden) return;
    const step = Math.max(1, Math.ceil((Math.max(1, p.max_active) + st.room) / 4));
    let next = st.room;
    if (perf.p95 > ROUGH_P95 || perf.janks > 10) next = Math.max(0, st.room - step);
    else if (st.tier === "full" && perf.p95 <= SMOOTH_P95 && perf.janks <= 2 && st.wanted > st.kept) next = Math.min(ROOM_MAX, st.room + step);
    if (next === st.room) return;
    st.room = next;
    try { localStorage.setItem(ROOM_KEY, String(next)); } catch (err) { console.warn("Spazio widget non salvato", err); }
    window.dispatchEvent(new CustomEvent("nuxiva-policy", { detail: p }));
  }

  pull();
  setInterval(pull, POLICY_EVERY);
  setInterval(adapt, ADAPT_EVERY);
  setInterval(report, REPORT_EVERY);
  setTimeout(report, 5000);
  window.nuxivaGovernor = {
    limit, measure, cost, poll, frameGap, STOP, device: DEVICE, refresh: pull, report,
    get tier() { return st.tier; },
    get policy() { return st.policy; },
    get spent() { return st.spent; },
    get room() { return st.room; },
    get capacity() { return st.policy && st.policy.enabled ? slotsFor(st.policy) : 0; },
    gpu: GPU,
  };
})();
