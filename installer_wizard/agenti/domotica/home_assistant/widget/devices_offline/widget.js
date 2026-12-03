(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ICONS = { camera: "camera", lock: "lock", alarm_control_panel: "shield", climate: "therm", vacuum: "home", water_heater: "drop", binary_sensor: "alert" };

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 8).map(obj).map((x) => ({ name: ctx.str(x.name, 40), domain: Object.hasOwn(ICONS, x.domain) ? x.domain : "binary_sensor",
      critical: x.critical === true, since: ctx.stamp(x.since) })).filter((x) => x.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0) };
  }

  NuxivaDesk.register("devices_offline", {
    headline(d, ctx) {
      const { items, more } = view(d, ctx);
      if (!items.length) return "";
      const tone = items[0].critical ? "bad" : "warn";
      return items.length + more === 1 ? { text: ctx.t("say_one", { name: items[0].name }), tone } : { text: ctx.count("say_many", items.length + more), tone };
    },
    render(el, d, ctx) {
      const { items, more } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="do-list" role="list">${items.map((x, i) => `<li class="do-item${x.critical ? " crit" : ""}" style="--i:${i}">
          <span class="do-ico" aria-hidden="true">${ctx.icon(ICONS[x.domain])}<i></i></span>
          <span class="do-text"><b>${ctx.esc(x.name)}</b><small>${ctx.esc([ctx.t(x.critical ? "critical" : "offline"), x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small></span>
        </li>`).join("")}</ul>
        ${more ? `<p class="do-foot">${ctx.esc(ctx.count("more", more))}</p>` : ""}
        <p class="do-foot wk-more">${ctx.esc(ctx.t("hint"))}</p>`;
    },
  });
})();
