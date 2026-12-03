(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    return ctx.arr(obj(d).rooms, 6).map(obj).map((r) => ({ area: ctx.str(r.area, 40), temp: ctx.num(r.temp), state: r.state === "hot" ? "hot" : "cold", hasClimate: Boolean(ctx.str(r.climate, 90)) })).filter((r) => r.area && r.temp !== null);
  }

  NuxivaDesk.register("room_temperature", {
    headline(d, ctx) {
      const r = view(d, ctx)[0];
      return r ? { text: ctx.t(`say_${r.state}`, { area: r.area, t: ctx.fmt(r.temp, { maximumFractionDigits: 1 }) }), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const rooms = view(d, ctx);
      if (!rooms.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="rt-list" role="list">${rooms.map((r, i) => `<li class="rt-item ${r.state}" style="--i:${i};--f:${Math.min(1, Math.max(0, (r.temp - 10) / 25))}">
          <span class="rt-therm" aria-hidden="true"><i></i></span>
          <span class="rt-text"><b>${ctx.esc(r.area)}</b><small>${ctx.esc(ctx.t(r.state))}</small><small class="wk-more">${ctx.esc(ctx.t(r.hasClimate ? `tip_${r.state}_climate` : `tip_${r.state}`))}</small></span>
          <span class="rt-val mono">${ctx.esc(ctx.fmt(r.temp, { maximumFractionDigits: 1 }))}°</span>
        </li>`).join("")}</ul>`;
    },
  });
})();
