(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 6).map(obj).map((x) => ({ name: ctx.str(x.name, 40), pct: ctx.num(x.pct), since: ctx.stamp(x.since) })).filter((x) => x.name);
  }

  NuxivaDesk.register("charging_now", {
    headline(d, ctx) {
      const items = view(d, ctx);
      if (!items.length) return "";
      if (items.every((x) => x.pct !== null && x.pct >= 100)) return { text: ctx.count("say_full", items.length), tone: "ok" };
      return items.length === 1 ? ctx.t("say_one", { name: items[0].name }) : ctx.count("say_many", items.length);
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="cn-list" role="list">${items.map((x, i) => `<li class="cn-item${x.pct !== null && x.pct >= 100 ? " full" : ""}" style="--i:${i};--p:${x.pct === null ? 0.5 : x.pct / 100}">
          <span class="cn-ring" aria-hidden="true"><svg viewBox="0 0 36 36"><circle cx="18" cy="18" r="15"/><circle class="v" cx="18" cy="18" r="15" pathLength="100"/></svg><b class="cn-bolt">${ctx.icon("bolt")}</b></span>
          <span class="cn-text"><b>${ctx.esc(x.name)}</b><small class="mono">${ctx.esc(x.pct !== null ? `${Math.round(x.pct)}%` : ctx.t("charging"))}</small>
            ${x.since ? `<small class="wk-more">${ctx.esc(ctx.t("plugged", { ago: ctx.ago(x.since) }))}</small>` : ""}</span>
        </li>`).join("")}</ul>`;
    },
  });
})();
