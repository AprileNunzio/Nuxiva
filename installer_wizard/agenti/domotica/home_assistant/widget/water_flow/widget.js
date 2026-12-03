(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    const data = obj(d);
    return { night: data.night === true, items: ctx.arr(data.items, 4).map(obj).map((x) => ({ name: ctx.str(x.name, 40), flow: Math.max(0, ctx.num(x.flow) ?? 0),
      running: Math.max(0, ctx.num(x.running) ?? 0), litres: Math.max(0, ctx.num(x.litres) ?? 0) })).filter((x) => x.name) };
  }

  const mins = (s) => Math.round(s / 60);

  NuxivaDesk.register("water_flow", {
    headline(d, ctx) {
      const x = view(d, ctx).items[0];
      return x ? { text: ctx.t("say_run", { n: mins(x.running) }), tone: "bad" } : "";
    },
    render(el, d, ctx) {
      const { night, items } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const x = items[0];
      el.innerHTML = `<div class="wf-hero">
          <span class="wf-tap" aria-hidden="true">${ctx.icon("drop")}<i></i><i></i><i></i></span>
          <span class="wf-text"><b class="mono">${ctx.esc(ctx.t("for", { n: mins(x.running) }))}</b><small>${ctx.esc(ctx.t(night ? "hint_night" : "hint_day"))}</small></span>
        </div>
        <dl class="wf-facts wk-more">
          <div><dt>${ctx.esc(ctx.t("rate"))}</dt><dd class="mono">${ctx.esc(ctx.fmt(x.flow, { maximumFractionDigits: 2 }))} L/min</dd></div>
          <div><dt>${ctx.esc(ctx.t("used"))}</dt><dd class="mono">${ctx.esc(ctx.fmt(x.litres))} L</dd></div>
          <div><dt>${ctx.esc(ctx.t("meter"))}</dt><dd>${ctx.esc(x.name)}</dd></div>
        </dl>`;
    },
  });
})();
