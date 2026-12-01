(() => {
  const ICON = { satellite: "mic", desktop: "cpu", display: "video", server: "server", esp32: "chip", android: "phone", ios: "phone", sensor: "gauge", other: "network" };
  const BARS = ["cpu", "ram", "gpu"];
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const state = (v, warn = 75, bad = 90) => (v >= bad ? "bad" : v >= warn ? "warn" : "");

  function rows(d, ctx) {
    return ctx.arr(obj(d).nodes, 24).map(obj).map((n) => {
      const m = obj(n.metrics);
      const metrics = {};
      for (const k of [...BARS, "temp", "disk", "battery"]) { const v = ctx.num(m[k]); if (v !== null) metrics[k] = v; }
      return { name: ctx.str(n.name, 40) || ctx.str(n.id, 40), type: Object.hasOwn(ICON, n.type) ? n.type : "other", online: n.online === true,
        metrics, ip: ctx.str(n.ip, 45), version: ctx.str(n.version, 24), seen: ctx.stamp(n.seen),
        models: ctx.arr(n.models, 3).map((x) => ctx.str(x, 40)).filter(Boolean) };
    }).filter((n) => n.name);
  }

  const load = (n) => Math.max(0, ...BARS.map((k) => n.metrics[k] ?? 0));

  NuxivaDesk.register("mesh_nodes", {
    headline(d, ctx) {
      const list = rows(d, ctx);
      if (!list.length) return "";
      const off = list.filter((n) => !n.online).length;
      if (off) return { text: ctx.count("say_off", off), tone: "warn" };
      const busy = list.filter((n) => load(n) >= 90).length;
      return busy ? { text: ctx.count("say_busy", busy), tone: "warn" } : { text: ctx.count("say_ok", list.length), tone: "ok" };
    },
    render(el, d, ctx) {
      const list = rows(d, ctx);
      const online = list.filter((n) => n.online).length;
      const head = ctx.head({ icon: "network", label: ctx.t("label"), chip: list.length ? ctx.t("chip", { on: online, all: list.length }) : "", live: online > 0, state: online < list.length ? "warn" : "ok" });
      if (!list.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      const tile = (n, i) => {
        const peak = load(n);
        const temp = n.metrics.temp;
        const bars = BARS.filter((k) => n.metrics[k] !== undefined).map((k) => `<span class="mn-m"><small>${ctx.esc(ctx.t(`m_${k}`))}</small>${ctx.bar(n.metrics[k], state(n.metrics[k]))}<b class="mono">${Math.round(n.metrics[k])}%</b></span>`).join("");
        const facts = [temp !== undefined ? `${Math.round(temp)} °C` : "", n.metrics.battery !== undefined ? `${ctx.t("battery")} ${Math.round(n.metrics.battery)}%` : "", n.ip, n.version ? `v${n.version}` : ""].filter(Boolean);
        return `<li class="mn-node${n.online ? "" : " off"}${peak >= 90 || (temp ?? 0) >= 82 ? " hot" : ""}" style="--i:${i}">
          <span class="mn-ic">${ctx.icon(ICON[n.type])}<i class="mn-dot" aria-hidden="true"></i></span>
          <span class="mn-txt"><b title="${ctx.esc(n.name)}">${ctx.esc(n.name)}</b><small>${ctx.esc(n.online ? (bars ? ctx.t("load", { n: Math.round(peak) }) : ctx.t(`t_${n.type}`)) : n.seen ? ctx.t("seen", { when: ctx.ago(n.seen) }) : ctx.t("offline"))}</small></span>
          ${n.online && bars ? `<span class="mn-bars wk-more">${bars}</span>` : ""}
          ${facts.length || n.models.length ? `<span class="mn-facts wk-more">${facts.map((f) => `<em class="mono">${ctx.esc(f)}</em>`).join("")}${n.models.map((m) => `<em class="mn-model">${ctx.icon("brain")}${ctx.esc(m)}</em>`).join("")}</span>` : ""}
        </li>`;
      };
      const sorted = [...list].sort((a, b) => (a.online - b.online) || load(b) - load(a));
      el.innerHTML = `${head}
        <div class="mn-sum"><span class="mn-big mono">${online}<small>/${list.length}</small></span><span class="mn-cap">${ctx.esc(ctx.count("online", online))}</span></div>
        <ul class="mn-grid" role="list">${sorted.map(tile).join("")}</ul>`;
    },
  });
})();
