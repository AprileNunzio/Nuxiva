(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const KINDS = new Set(["moisture", "conductivity", "temperature", "brightness", "humidity"]);

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 6).map(obj).map((x) => ({ name: ctx.str(x.name, 40), moisture: ctx.num(x.moisture), since: ctx.stamp(x.since),
      issues: ctx.arr(x.issues, 4).map(obj).filter((i) => KINDS.has(i.kind) && (i.way === "low" || i.way === "high")).map((i) => `${i.kind}_${i.way}`) })).filter((x) => x.name);
  }

  NuxivaDesk.register("plant_care", {
    headline(d, ctx) {
      const items = view(d, ctx);
      if (!items.length) return "";
      const x = items[0];
      return items.length === 1 ? { text: ctx.t(x.issues.includes("moisture_low") ? "say_water" : "say_care", { name: x.name }), tone: "warn" } : { text: ctx.count("say_many", items.length), tone: "warn" };
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="pc-list" role="list">${items.map((x, i) => `<li class="pc-item${x.issues.includes("moisture_low") ? " dry" : ""}" style="--i:${i}">
          <span class="pc-pot" aria-hidden="true"><i class="leaf l1"></i><i class="leaf l2"></i><i class="leaf l3"></i><b></b></span>
          <span class="pc-text"><b>${ctx.esc(x.name)}</b><small>${ctx.esc(x.issues.length ? x.issues.map((k) => ctx.t(k)).join(", ") : ctx.t("generic"))}</small>
            <small class="mono wk-more">${ctx.esc([x.moisture !== null ? ctx.t("soil", { n: ctx.fmt(x.moisture) }) : "", x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small></span>
        </li>`).join("")}</ul>`;
    },
  });
})();
