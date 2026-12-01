(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ADVICE = new Set(["ventilate", "dry", "humidify"]);

  function view(d, ctx) {
    return ctx.arr(obj(d).rooms, 6).map(obj).map((r) => ({ area: ctx.str(r.area, 40), advice: ADVICE.has(r.advice) ? r.advice : "",
      weight: Math.min(2, Math.max(0, ctx.num(r.weight) ?? 0)), co2: ctx.num(r.co2), hum: ctx.num(r.hum), temp: ctx.num(r.temp) })).filter((r) => r.area);
  }

  const gauge = (ctx, cls, value, unit, ratio) => value === null ? "" : `<span class="ia-g ${cls}" style="--r:${Math.min(1, Math.max(0, ratio))}"><i aria-hidden="true"></i><b class="mono">${Math.round(value)}</b><small>${ctx.esc(unit)}</small></span>`;

  NuxivaDesk.register("indoor_air", {
    headline(d, ctx) {
      const top = view(d, ctx).find((r) => r.advice);
      return top ? { text: ctx.t(`say_${top.advice}`, { area: top.area }), tone: top.weight > 1 ? "bad" : "warn" } : "";
    },
    render(el, d, ctx) {
      const rooms = view(d, ctx);
      const off = rooms.filter((r) => r.advice);
      const head = ctx.head({ icon: "wind", label: ctx.t("label"), chip: off.length ? ctx.count("chip", off.length) : "" });
      if (!rooms.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}
        <ul class="ia-rooms" role="list">${rooms.map((r, i) => `<li class="ia-room w${r.weight}${r.advice ? "" : " wk-more"}" style="--i:${i}">
          <span class="ia-area"><b>${ctx.esc(r.area)}</b>${r.advice ? `<small>${ctx.icon(r.advice === "ventilate" ? "wind" : "drop")}${ctx.esc(ctx.t(`do_${r.advice}`))}</small>` : ""}</span>
          <span class="ia-gauges">${gauge(ctx, `co2${r.co2 >= 1500 ? " top" : r.co2 >= 1000 ? " hi" : ""}`, r.co2, "ppm", (r.co2 - 400) / 1600)}${gauge(ctx, "hum", r.hum, "%", r.hum / 100)}<span class="wk-more">${gauge(ctx, "temp", r.temp, "°", (r.temp - 10) / 20)}</span></span>
        </li>`).join("")}</ul>`;
    },
  });
})();
