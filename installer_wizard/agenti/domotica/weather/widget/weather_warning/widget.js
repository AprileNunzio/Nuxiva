(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const COLORS = new Set(["yellow", "orange", "red"]);

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 4).map(obj).map((a) => ({ event: ctx.str(a.event, 120), headline: ctx.str(a.headline, 200), description: ctx.str(a.description, 600),
      area: ctx.str(a.area, 120), onset: ctx.stamp(a.onset), expires: ctx.stamp(a.expires), color: COLORS.has(a.color) ? a.color : "yellow" })).filter((a) => a.event);
    return { items, place: ctx.str(data.place, 60) };
  }

  const span = (ctx, a) => {
    const opts = { weekday: "short", hour: "2-digit", minute: "2-digit" };
    if (a.onset && a.expires) return ctx.t("span", { from: ctx.when(a.onset, opts), to: ctx.when(a.expires, opts) });
    return a.expires ? ctx.t("until", { to: ctx.when(a.expires, opts) }) : "";
  };

  NuxivaDesk.register("weather_warning", {
    headline(d, ctx) {
      const a = view(d, ctx).items[0];
      return a ? { text: ctx.t(`say_${a.color}`, { event: a.event }), tone: a.color === "yellow" ? "warn" : "bad" } : "";
    },
    render(el, d, ctx) {
      const { items, place } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="ww-list" role="list">${items.map((a, i) => `<li class="ww-item ${a.color}" style="--i:${i}">
          <span class="ww-flag" aria-hidden="true">${ctx.icon("storm")}</span>
          <span class="ww-text"><b>${ctx.esc(a.event)}</b><small>${ctx.esc([ctx.t(`lvl_${a.color}`), span(ctx, a)].filter(Boolean).join(" · "))}</small>
            ${a.headline ? `<small class="wk-more">${ctx.esc(a.headline)}</small>` : ""}
            ${a.description && i === 0 ? `<p class="ww-desc wk-more">${ctx.esc(a.description)}</p>` : ""}
            ${a.area || place ? `<small class="ww-area wk-more">${ctx.esc(a.area || place)}</small>` : ""}</span>
        </li>`).join("")}</ul>`;
    },
  });
})();
