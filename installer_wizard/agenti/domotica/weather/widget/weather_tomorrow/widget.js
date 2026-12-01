(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ICONS = new Set(["clear", "night", "partly", "night_partly", "cloudy", "fog", "drizzle", "rain", "snow", "storm"]);
  const ITEMS = { umbrella: "drop", boots: "snow", gloves: "therm", windproof: "wind", sunscreen: "sun", light: "sparkle" };
  const REASONS = new Set(["rain", "snow", "cold", "hot", "wind", "swing"]);

  function view(d, ctx) {
    const data = obj(d), day = obj(data.day), adv = obj(data.advice);
    return {
      place: ctx.str(data.place, 60), icon: ICONS.has(day.icon) ? day.icon : "cloudy",
      tmin: ctx.num(day.tmin), tmax: ctx.num(day.tmax), rain: ctx.num(day.rain), gust: ctx.num(day.gust), uv: ctx.num(day.uv),
      layers: Math.max(0, Math.min(4, Math.trunc(ctx.num(adv.layers) ?? 0))), swing: ctx.num(adv.swing),
      items: ctx.arr(adv.items, 6).filter((x) => Object.hasOwn(ITEMS, x)), reasons: ctx.arr(adv.reasons, 6).filter((x) => REASONS.has(x)),
    };
  }

  const tip = (v, ctx) => ctx.t(`layers_${v.layers}`) + (v.items.length ? ` ${ctx.t("bring", { what: v.items.map((x) => ctx.t(`i_${x}`)).join(", ") })}` : "");
  const lead = (v, ctx) => (v.reasons.length ? ctx.t(`r_${v.reasons[0]}`, { n: Math.abs(v.swing ?? 0), dir: ctx.t((v.swing ?? 0) > 0 ? "warmer" : "colder") }) : ctx.t("r_none"));

  NuxivaDesk.register("weather_tomorrow", {
    headline(d, ctx) {
      const v = view(d, ctx);
      if (v.tmax === null) return "";
      return { text: `${lead(v, ctx)} · ${ctx.t(`layers_${v.layers}`)}`, tone: v.reasons.some((r) => r === "snow" || r === "cold" || r === "wind") ? "warn" : "" };
    },
    render(el, d, ctx) {
      const v = view(d, ctx);
      const head = ctx.head({ icon: "partly", label: ctx.t("label"), title: v.place });
      if (v.tmax === null) { el.innerHTML = `${head}${ctx.empty(ctx.tc("waiting"))}`; return; }
      const wx = window.NuxivaWeatherIcons ? window.NuxivaWeatherIcons.icon(v.icon, 64) : ctx.icon("partly");
      const facts = [v.rain !== null ? [ "drop", `${Math.round(v.rain)}%`, ctx.t("f_rain")] : null, v.gust !== null ? ["wind", `${Math.round(v.gust)} km/h`, ctx.t("f_gust")] : null, v.uv !== null ? ["sun", ctx.fmt(v.uv, { maximumFractionDigits: 0 }), ctx.t("f_uv")] : null].filter(Boolean);
      el.innerHTML = `${head}
        <div class="wt-hero">
          <span class="wt-ic">${wx}</span>
          <span class="wt-temp"><b class="mono">${Math.round(v.tmax)}°</b><small class="mono">${v.tmin !== null ? `${Math.round(v.tmin)}°` : ""}</small></span>
          <span class="wt-lead">${ctx.esc(lead(v, ctx))}</span>
        </div>
        <div class="wt-tip"><span class="wt-layers" aria-hidden="true">${[0, 1, 2, 3].map((i) => `<i class="${i < v.layers ? "on" : ""}"></i>`).join("")}</span><span>${ctx.esc(tip(v, ctx))}</span></div>
        ${v.items.length ? `<div class="wt-items">${v.items.map((x, i) => `<span style="--i:${i}">${ctx.icon(ITEMS[x])}${ctx.esc(ctx.t(`i_${x}`))}</span>`).join("")}</div>` : ""}
        ${facts.length ? `<div class="wt-facts wk-more">${facts.map(([ic, val, lab]) => `<span>${ctx.icon(ic)}<b class="mono">${ctx.esc(val)}</b><small>${ctx.esc(lab)}</small></span>`).join("")}</div>` : ""}`;
    },
  });
})();
