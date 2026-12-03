(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 6).map(obj).map((x) => ({ name: ctx.str(x.name, 48), installed: ctx.str(x.installed, 24), latest: ctx.str(x.latest, 24),
      progress: x.progress === true, since: ctx.stamp(x.since) })).filter((x) => x.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0), older: Math.max(0, ctx.num(data.older) ?? 0) };
  }

  NuxivaDesk.register("device_updates", {
    headline(d, ctx) {
      const { items, more } = view(d, ctx);
      if (!items.length) return "";
      return items.length + more === 1 ? ctx.t("say_one", { name: items[0].name }) : ctx.count("say_many", items.length + more);
    },
    render(el, d, ctx) {
      const { items, more, older } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="du-list" role="list">${items.map((x, i) => `<li class="du-item${x.progress ? " busy" : ""}" style="--i:${i}">
          <span class="du-arrow" aria-hidden="true">${ctx.icon("download")}</span>
          <span class="du-text"><b>${ctx.esc(x.name)}</b><small class="mono">${x.installed ? `${ctx.esc(x.installed)} → ` : ""}<em>${ctx.esc(x.latest || ctx.t("new"))}</em></small>
            ${x.since ? `<small class="wk-more">${ctx.esc(ctx.t(x.progress ? "installing" : "out", { ago: ctx.ago(x.since) }))}</small>` : ""}</span>
        </li>`).join("")}</ul>
        ${more ? `<p class="du-foot">${ctx.esc(ctx.count("more", more))}</p>` : ""}
        ${older ? `<p class="du-foot wk-more">${ctx.esc(ctx.count("older", older))}</p>` : ""}`;
    },
  });
})();
