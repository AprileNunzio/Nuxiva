(() => {
  const NETWORKS = { github: "star", facebook: "users", instagram: "camera", x: "chat" };
  const STATES = new Set(["ok", "stale", "loading", "needs_key", "limited", "denied", "missing", "error"]);
  const shown = new Map();
  const spoken = new Set();
  const KINDS = new Set(["milestone", "gain", "recap_gain", "recap_flat"]);
  const VARIANTS = 3;
  const reduced = () => window.matchMedia && window.matchMedia("(prefers-reduced-motion: reduce)").matches;
  const obj = (v) => (v && typeof v === "object" ? v : {});

  const items = (d, ctx) => ctx.arr(obj(d).items, 8).filter((x) => x && typeof x === "object" && Object.hasOwn(NETWORKS, x.network)).map((x) => ({
    network: x.network, key: `${x.network}:${ctx.str(x.target, 120)}`, label: ctx.str(x.label, 80) || ctx.str(x.target, 80),
    value: ctx.num(x.value), gain: ctx.num(x.gain), at: ctx.num(x.at), state: STATES.has(x.state) ? x.state : "error", extra: obj(x.extra),
  }));

  const note = (it, ctx) => {
    if (it.state === "ok" || it.state === "stale") return it.state === "stale" && it.at ? ctx.t("stale", { when: ctx.ago(it.at) }) : "";
    return ctx.t(`s_${it.state}`);
  };

  const gain = (it, ctx) => (it.gain && it.gain > 0 ? `<span class="ss-gain">${ctx.esc(ctx.t("gain_today", { n: ctx.fmt(it.gain, { notation: "compact" }) }))}</span>` : "");

  const extras = (it, ctx) => Object.entries(it.extra).filter(([k, v]) => ["forks", "watchers", "issues", "following", "posts"].includes(k) && Number.isFinite(Number(v)))
    .map(([k, v]) => `<span class="ss-x"><b>${ctx.esc(ctx.fmt(v, { notation: "compact" }))}</b> ${ctx.esc(ctx.t(`x_${k}`))}</span>`).join("");

  const tile = (it, ctx) => {
    const value = it.value === null ? "—" : ctx.fmt(it.value);
    const warn = it.state !== "ok" && it.state !== "stale" && it.state !== "loading";
    return `<li class="ss-tile ss-${it.network}${warn ? " ss-warn" : ""}" data-key="${ctx.esc(it.key)}">
      <span class="ss-ic" aria-hidden="true">${ctx.icon(NETWORKS[it.network])}</span>
      <span class="ss-body"><span class="ss-num" data-value="${it.value ?? ""}" role="status">${ctx.esc(value)}</span>
        <span class="ss-unit">${ctx.esc(ctx.t(`unit_${it.network}`))}</span>
        <small class="ss-label">${ctx.esc(it.label)}</small>${note(it, ctx) ? `<small class="ss-note">${ctx.esc(note(it, ctx))}</small>` : ""}</span>
      ${gain(it, ctx)}<span class="ss-more">${extras(it, ctx)}</span></li>`;
  };

  const tween = (el, to, ctx) => {
    const from = Number(shown.get(el.closest("li").dataset.key));
    shown.set(el.closest("li").dataset.key, to);
    if (!Number.isFinite(from) || from === to || reduced() || ctx.resting(el)) return;
    const start = performance.now(), span = 900;
    const step = (now) => {
      const p = Math.min(1, (now - start) / span), e = 1 - (1 - p) ** 3;
      el.textContent = ctx.fmt(Math.round(from + (to - from) * e));
      if (p < 1 && el.isConnected) requestAnimationFrame(step);
    };
    requestAnimationFrame(step);
  };

  const hash = (text) => [...String(text)].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);

  const talk = (d, ctx, el) => {
    const t = obj(obj(d).talk), id = ctx.str(t.id, 40);
    if (!id || spoken.has(id) || !KINDS.has(t.kind) || !Object.hasOwn(NETWORKS, t.network) || ctx.resting(el)) return;
    spoken.add(id);
    if (spoken.size > 64) spoken.delete(spoken.values().next().value);
    const label = ctx.str(t.label, 60).split("/").pop();
    const text = ctx.t(`talk_${t.kind}_${hash(id) % VARIANTS}`, {
      label, unit: ctx.t(`unit_${t.network}`), n: ctx.fmt(ctx.num(t.n) ?? 0), gain: ctx.fmt(Math.max(0, ctx.num(t.gain) ?? 0)),
    });
    if (text) ctx.speak(text);
  };

  NuxivaDesk.register("social_stats", {
    headline(d, ctx) {
      const rows = items(d, ctx).filter((x) => x.value !== null);
      if (!rows.length) return "";
      const first = rows[0];
      return { text: ctx.t(first.network === "github" ? "say_stars" : "say_followers", { n: ctx.fmt(first.value, { notation: "compact" }) }), tone: "ok" };
    },
    render(el, d, ctx) {
      const rows = items(d, ctx);
      const who = ctx.str(obj(obj(d).person).name, 40);
      const head = ctx.head({ icon: "star", label: ctx.t("label"), title: who, live: rows.some((r) => r.state === "ok") });
      if (!rows.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("empty"))}`; return; }
      el.innerHTML = `${head}<ul class="ss-list ss-n${Math.min(rows.length, 4)}">${rows.map((r) => tile(r, ctx)).join("")}</ul>`;
      el.querySelectorAll(".ss-num").forEach((n) => { const v = Number(n.dataset.value); if (n.dataset.value !== "" && Number.isFinite(v)) tween(n, v, ctx); });
      talk(d, ctx, el);
    },
  });
})();
