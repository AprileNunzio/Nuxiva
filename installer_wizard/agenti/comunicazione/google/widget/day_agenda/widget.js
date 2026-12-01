(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const KIND_ICON = { appointment: "clock", event: "calendar", birthday: "gift" };

  function rows(d, ctx) {
    return ctx.arr(obj(d).items, 8).map(obj).map((x) => ({ title: ctx.str(x.title, 100), where: ctx.str(x.where, 80), start: ctx.num(x.start), end: ctx.num(x.end),
      allDay: x.all_day === true, kind: Object.hasOwn(KIND_ICON, x.kind) ? x.kind : "appointment" })).filter((x) => x.start !== null && x.end !== null);
  }

  const dayKey = (s) => { const d = new Date(s * 1000); return `${d.getFullYear()}-${d.getMonth()}-${d.getDate()}`; };
  const dayLabel = (s, ctx) => {
    const today = new Date(); const d = new Date(s * 1000);
    const diff = Math.round((new Date(d.toDateString()) - new Date(today.toDateString())) / 86400000);
    return diff <= 0 ? ctx.t("today") : diff === 1 ? ctx.t("tomorrow") : ctx.when(s, { weekday: "long", day: "numeric" });
  };
  const span = (x, ctx) => (x.allDay ? ctx.t("all_day") : `${ctx.when(x.start)} – ${ctx.when(x.end)}`);
  const name = (x, ctx) => x.title || ctx.t(`busy_${x.kind}`);

  const impl = {
    headline(d, ctx) {
      const list = rows(d, ctx);
      const now = ctx.now();
      const next = list.find((x) => !x.allDay && x.end > now);
      if (!next) return list.length ? { text: ctx.count("say_count", list.length) } : "";
      if (next.start <= now) return { text: ctx.t("say_now", { title: name(next, ctx) }) };
      return { text: ctx.t("say_next", { title: name(next, ctx), time: ctx.when(next.start) }), tone: next.start - now <= 1800 ? "warn" : "" };
    },
    render(el, d, ctx) {
      impl.destroy(el);
      const data = obj(d);
      const list = rows(data, ctx);
      const head = ctx.head({ icon: "calendar", label: ctx.t("label"), title: ctx.str(data.person, 40), chip: list.length ? ctx.count("count", list.length) : "" });
      if (!list.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      const now = ctx.now();
      const next = list.find((x) => !x.allDay && x.end > now) || list[0];
      const groups = new Map();
      for (const x of list) { const k = dayKey(x.start); if (!groups.has(k)) groups.set(k, []); groups.get(k).push(x); }
      el.innerHTML = `${head}
        <div class="ag-hero${next.start <= now && !next.allDay ? " live" : ""}">
          <span class="ag-ic">${ctx.icon(KIND_ICON[next.kind])}</span>
          <span class="ag-main"><b>${ctx.esc(name(next, ctx))}</b><small>${ctx.esc([dayLabel(next.start, ctx), span(next, ctx), next.where].filter(Boolean).join(" · "))}</small>
            <em class="ag-count"></em>${next.start <= now && !next.allDay ? '<span class="ag-prog"><i></i></span>' : ""}</span>
        </div>
        <div class="ag-days wk-more">${[...groups.values()].map((items) => `<section class="ag-day"><h4>${ctx.esc(dayLabel(items[0].start, ctx))}</h4><ol>${items.map((x, i) => `<li class="${x === next ? "next" : ""}${x.start <= now && x.end > now ? " live" : ""}" style="--i:${i}">
            <span class="ag-time mono">${ctx.esc(x.allDay ? ctx.t("all_day") : ctx.when(x.start))}</span><span class="ag-dot" aria-hidden="true"></span>
            <span class="ag-txt"><b>${ctx.esc(name(x, ctx))}</b>${x.where ? `<small>${ctx.icon("pin")}${ctx.esc(x.where)}</small>` : ""}</span></li>`).join("")}</ol></section>`).join("")}</div>`;
      const count = el.querySelector(".ag-count");
      const bar = el.querySelector(".ag-prog i");
      const tick = () => {
        const t = ctx.now();
        if (count) count.textContent = next.allDay ? "" : next.start > t ? ctx.t("in", { when: ctx.ago(next.start) }) : next.end > t ? ctx.t("ends", { when: ctx.ago(next.end) }) : "";
        if (bar) bar.style.transform = `scaleX(${Math.min(1, Math.max(0, (t - next.start) / (next.end - next.start))).toFixed(4)})`;
      };
      tick();
      el._agTimer = setInterval(() => { if (!ctx.resting(el)) tick(); }, 30000);
    },
    destroy(el) { if (el._agTimer) { clearInterval(el._agTimer); el._agTimer = null; } },
  };
  NuxivaDesk.register("day_agenda", impl);
})();
