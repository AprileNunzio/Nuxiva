(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 6).map(obj).map((x) => ({ name: ctx.str(x.name, 40), area: ctx.str(x.area, 40), done: x.state === "done",
      start: ctx.stamp(x.start), end: ctx.stamp(x.done), ran: Math.max(0, ctx.num(x.ran) ?? 0), watts: Math.max(0, ctx.num(x.watts) ?? 0), peak: Math.max(0, ctx.num(x.peak) ?? 0) })).filter((x) => x.name);
  }

  const hm = (s) => { const m = Math.round(s / 60); return m >= 60 ? `${Math.floor(m / 60)}h ${String(m % 60).padStart(2, "0")}m` : `${m} min`; };

  NuxivaDesk.register("appliance_cycle", {
    headline(d, ctx) {
      const x = view(d, ctx)[0];
      if (!x) return "";
      return x.done ? { text: ctx.t("say_done", { name: x.name }), tone: "ok" } : { text: ctx.t("say_running", { name: x.name }) };
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const now = ctx.now();
      el.innerHTML = `<ul class="ap-list" role="list">${items.map((x, i) => `<li class="ap-item${x.done ? " done" : ""}" style="--i:${i}">
          <span class="ap-drum" aria-hidden="true"><i></i>${x.done ? ctx.icon("check") : ""}</span>
          <span class="ap-text"><b>${ctx.esc(x.name)}</b><small>${ctx.esc(x.done ? ctx.t("finished", { ago: x.end ? ctx.ago(x.end) : "" }) : ctx.t("for", { time: x.start ? hm(now - x.start) : "" }))}</small>
            <small class="mono wk-more">${ctx.esc([x.area, x.done ? ctx.t("lasted", { time: hm(x.ran) }) : `${ctx.fmt(x.watts)} W`, ctx.t("peak", { w: ctx.fmt(x.peak) })].filter(Boolean).join(" · "))}</small></span>
        </li>`).join("")}</ul>`;
    },
  });
})();
