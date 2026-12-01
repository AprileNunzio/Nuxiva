(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 3).map(obj).map((x) => ({ name: ctx.str(x.name, 40), at: ctx.stamp(x.at) })).filter((x) => x.name && x.at !== null);
  }

  NuxivaDesk.register("doorbell_ring", {
    headline(d, ctx) {
      const x = view(d, ctx)[0];
      return x ? { text: ctx.t("say_ring", { name: x.name }), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const x = items[0];
      el.innerHTML = `<div class="db-hero" role="status">
          <span class="db-bell" aria-hidden="true"><b></b><b></b><b></b>${ctx.icon("bell")}</span>
          <span class="db-text"><b>${ctx.esc(ctx.t("title"))}</b><small>${ctx.esc(`${x.name} · ${ctx.when(x.at)}`)}</small></span>
        </div>
        ${items.length > 1 ? `<p class="db-more wk-more">${ctx.esc(items.slice(1).map((r) => `${r.name} ${ctx.when(r.at)}`).join(" · "))}</p>` : ""}`;
    },
  });
})();
