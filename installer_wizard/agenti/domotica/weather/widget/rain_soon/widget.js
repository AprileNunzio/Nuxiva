(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    const data = obj(d);
    return { kind: data.level === "stops" ? "stops" : data.level === "starts" ? "starts" : "", minutes: Math.max(0, ctx.num(data.minutes) ?? 0),
      peak: Math.max(0, ctx.num(data.peak) ?? 0), slots: ctx.arr(data.slots, 8).map((r) => ctx.num(r)), place: ctx.str(data.place, 60) };
  }

  NuxivaDesk.register("rain_soon", {
    headline(d, ctx) {
      const v = view(d, ctx);
      return v.kind ? { text: ctx.t(`say_${v.kind}`, { n: v.minutes }), tone: v.kind === "starts" ? "warn" : "ok" } : "";
    },
    render(el, d, ctx) {
      const v = view(d, ctx);
      if (!v.kind) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const top = Math.max(1, v.peak);
      el.innerHTML = `<div class="rs-hero ${v.kind}">
          <span class="rs-cloud" aria-hidden="true">${ctx.icon(v.kind === "starts" ? "rain" : "partly")}<span class="rs-drops"><i></i><i></i><i></i></span></span>
          <span class="rs-text"><b class="mono">${ctx.esc(ctx.t("in", { n: v.minutes }))}</b><small>${ctx.esc(ctx.t(`title_${v.kind}`))}</small></span>
        </div>
        <div class="rs-bars wk-more" role="img" aria-label="${ctx.esc(ctx.t("chart"))}">${v.slots.map((r, i) => `<span style="--h:${r === null ? 0 : Math.min(1, r / top)};--i:${i}"><i></i><small class="mono">${i * 15}'</small></span>`).join("")}</div>
        ${v.place ? `<p class="rs-place wk-more">${ctx.esc(v.place)}</p>` : ""}`;
    },
  });
})();
