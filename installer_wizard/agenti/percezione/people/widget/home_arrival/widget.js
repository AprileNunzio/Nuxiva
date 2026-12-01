(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const HUES = [152, 200, 265, 320, 28, 48];

  const hue = (s) => HUES[[...s].reduce((a, c) => (a * 31 + c.codePointAt(0)) >>> 0, 7) % HUES.length];
  const initials = (name) => name.split(/\s+/).filter(Boolean).slice(0, 2).map((w) => [...w][0].toUpperCase()).join("");

  function rows(d, ctx) {
    return ctx.arr(obj(d).items, 6).map(obj).map((x) => ({ name: ctx.str(x.name, 60), away: ctx.num(x.away), at: ctx.stamp(x.at) })).filter((x) => x.name);
  }

  const span = (s, ctx) => {
    if (s === null || s < 60) return "";
    const h = s / 3600;
    return h >= 24 ? ctx.count("days", Math.round(h / 24)) : h >= 1 ? ctx.count("hours", Math.round(h)) : ctx.count("minutes", Math.round(s / 60));
  };

  NuxivaDesk.register("home_arrival", {
    headline(d, ctx) {
      const list = rows(d, ctx);
      if (!list.length) return "";
      return list.length === 1 ? { text: ctx.t("say_one", { name: list[0].name.split(" ")[0] }), tone: "ok" } : { text: ctx.t("say_many", { names: list.map((x) => x.name.split(" ")[0]).join(", ") }), tone: "ok" };
    },
    render(el, d, ctx) {
      const list = rows(d, ctx);
      if (!list.length) { el.innerHTML = `${ctx.head({ icon: "home", label: ctx.t("label") })}${ctx.empty(ctx.t("none"))}`; return; }
      const [main, ...rest] = list;
      const away = span(main.away, ctx);
      el.innerHTML = `${ctx.head({ icon: "home", label: ctx.t("label"), chip: main.at ? ctx.ago(main.at) : "" })}
        <div class="ha-hero" style="--h:${hue(main.name)}">
          <span class="ha-door" aria-hidden="true"><i></i><i></i><i></i></span>
          <span class="ha-avatar" aria-hidden="true">${ctx.esc(initials(main.name))}</span>
          <span class="ha-txt"><b>${ctx.esc(ctx.t("back", { name: main.name.split(" ")[0] }))}</b>${away ? `<small>${ctx.esc(ctx.t("away", { span: away }))}</small>` : ""}</span>
        </div>
        ${rest.length ? `<ul class="ha-more wk-more" role="list">${rest.map((x) => `<li style="--h:${hue(x.name)}"><span class="ha-mini">${ctx.esc(initials(x.name))}</span><span>${ctx.esc(x.name)}</span><small>${ctx.esc(x.at ? ctx.ago(x.at) : "")}</small></li>`).join("")}</ul>` : ""}`;
    },
  });
})();
