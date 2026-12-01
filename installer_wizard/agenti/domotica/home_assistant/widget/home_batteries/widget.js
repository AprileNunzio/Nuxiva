(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 10).map(obj).map((b) => ({ name: ctx.str(b.name, 40), area: ctx.str(b.area, 40), pct: ctx.num(b.pct) })).filter((b) => b.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0), fine: Math.max(0, ctx.num(data.fine) ?? 0) };
  }

  const tone = (pct) => (pct === null || pct <= 8 ? "crit" : pct <= 15 ? "warn" : "low");

  NuxivaDesk.register("home_batteries", {
    headline(d, ctx) {
      const { items, more } = view(d, ctx);
      if (!items.length) return "";
      const worst = items[0];
      const t = tone(worst.pct) === "crit" ? "bad" : "warn";
      return items.length + more === 1 ? { text: ctx.t("say_one", { name: worst.name }), tone: t } : { text: ctx.count("say_many", items.length + more), tone: t };
    },
    render(el, d, ctx) {
      const { items, more, fine } = view(d, ctx);
      const head = ctx.head({ icon: "bolt", label: ctx.t("label"), chip: items.length ? ctx.count("chip", items.length + more) : "" });
      if (!items.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}
        <ul class="hb-list" role="list">${items.map((b, i) => `<li class="hb-item ${tone(b.pct)}" style="--i:${i};--p:${b.pct === null ? 0.04 : Math.max(0.04, b.pct / 100)}">
          <span class="hb-cell" aria-hidden="true"><i></i></span>
          <span class="hb-name"><b>${ctx.esc(b.name)}</b>${b.area ? `<small class="wk-more">${ctx.esc(b.area)}</small>` : ""}</span>
          <span class="hb-pct mono">${b.pct === null ? ctx.esc(ctx.t("low")) : `${Math.round(b.pct)}%`}</span>
        </li>`).join("")}</ul>
        ${more ? `<p class="hb-foot">${ctx.esc(ctx.count("more", more))}</p>` : ""}
        ${fine ? `<p class="hb-foot wk-more">${ctx.esc(ctx.count("fine", fine))}</p>` : ""}`;
    },
  });
})();
