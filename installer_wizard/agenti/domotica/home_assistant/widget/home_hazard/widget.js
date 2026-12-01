(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const KINDS = { smoke: "fire", carbon_monoxide: "wind", gas: "fire", heat: "therm", moisture: "drop", safety: "shield", problem: "alert" };

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 8).map(obj).map((x) => ({ kind: Object.hasOwn(KINDS, x.kind) ? x.kind : "problem", name: ctx.str(x.name, 40),
      area: ctx.str(x.area, 40), since: ctx.stamp(x.since), weight: ctx.num(x.weight) ?? 1 })).filter((x) => x.name);
  }

  NuxivaDesk.register("home_hazard", {
    headline(d, ctx) {
      const top = view(d, ctx)[0];
      if (!top) return "";
      return { text: ctx.t(`say_${top.kind}`, { area: top.area || top.name }), tone: top.weight >= 2 ? "bad" : "warn" };
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const top = items[0];
      el.innerHTML = `<div class="hz-hero k-${top.kind}${top.weight >= 2 ? " danger" : ""}" role="alert">
          <span class="hz-beacon" aria-hidden="true"><i></i><i></i>${ctx.icon(KINDS[top.kind])}</span>
          <span class="hz-text"><b>${ctx.esc(ctx.t(`title_${top.kind}`))}</b><small>${ctx.esc([top.area, top.since ? ctx.ago(top.since) : ""].filter(Boolean).join(" · "))}</small></span>
        </div>
        <p class="hz-act">${ctx.esc(ctx.t(`act_${top.kind}`))}</p>
        ${items.length > 1 ? `<ul class="hz-list wk-more" role="list">${items.slice(1).map((x) => `<li>${ctx.icon(KINDS[x.kind])}<b>${ctx.esc(x.name)}</b><small>${ctx.esc([x.area, x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small></li>`).join("")}</ul>` : ""}`;
    },
  });
})();
