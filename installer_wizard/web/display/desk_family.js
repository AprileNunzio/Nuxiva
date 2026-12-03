(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const SIDES = new Set(["low", "high"]);
  const MAX = 8;

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, MAX).map(obj).map((x) => ({ name: ctx.str(x.name, 40), area: ctx.str(x.area, 40), value: ctx.num(x.value), unit: ctx.str(x.unit, 12),
      side: SIDES.has(x.side) ? x.side : "", state: ctx.str(x.state, 24), cls: ctx.str(x.class, 24), critical: x.critical === true, since: ctx.stamp(x.since) })).filter((x) => x.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0), kind: ["range", "on", "state"].includes(data.kind) ? data.kind : "on" };
  }

  const valueText = (ctx, x) => (x.value === null ? "" : `${ctx.fmt(x.value, { maximumFractionDigits: Math.abs(x.value) < 10 ? 1 : 0 })}${x.unit ? ` ${x.unit}` : ""}`);

  function list(cfg) {
    const ico = String(cfg.icon || "alert");
    return {
      headline(d, ctx) {
        const { items, more } = view(d, ctx);
        if (!items.length) return "";
        const tone = items.some((x) => x.critical) ? "bad" : "warn";
        const x = items[0];
        return items.length + more === 1
          ? { text: ctx.t("say_one", { name: x.name, area: x.area || x.name, value: valueText(ctx, x) }), tone }
          : { text: ctx.count("say", items.length + more), tone };
      },
      render(el, d, ctx) {
        const { items, more, kind } = view(d, ctx);
        if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
        const alert = items.some((x) => x.critical);
        el.innerHTML = `<ul class="wf-list${alert ? " alert" : ""}" role="list">${items.map((x, i) => `<li class="wf-item${x.critical ? " crit" : ""}" style="--i:${i}">
            <span class="wf-ico" aria-hidden="true">${ctx.icon(ico)}<i></i></span>
            <span class="wf-text"><b>${ctx.esc(x.name)}</b><small>${ctx.esc([x.area, kind === "range" && x.side ? ctx.t(`side_${x.side}`) : x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small>
              ${kind === "range" && x.since ? `<small class="wk-more">${ctx.esc(ctx.ago(x.since))}</small>` : ""}</span>
            ${x.value !== null ? `<span class="wf-val mono">${ctx.esc(valueText(ctx, x))}</span>` : ""}
          </li>`).join("")}</ul>
          ${more ? `<p class="wf-foot">${ctx.esc(ctx.count("more", more))}</p>` : ""}`;
      },
    };
  }

  window.NuxivaFamily = Object.freeze({ list });
})();
