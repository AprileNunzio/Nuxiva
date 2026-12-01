(() => {
  const C = 2 * Math.PI * 52;
  const obj = (v) => (v && typeof v === "object" ? v : {});

  function rows(d, ctx) {
    return ctx.arr(obj(d).timers, 12).map(obj).map((t) => ({ id: ctx.str(t.id, 16), label: ctx.str(t.label, 60), start: ctx.num(t.start), end: ctx.num(t.end), done: t.done === true }))
      .filter((t) => t.start !== null && t.end !== null && t.end > t.start).sort((a, b) => (b.done - a.done) || a.end - b.end);
  }

  const clock = (s) => {
    const v = Math.max(0, Math.ceil(s));
    const h = Math.floor(v / 3600), m = Math.floor((v % 3600) / 60), sec = v % 60;
    return h ? `${h}:${String(m).padStart(2, "0")}:${String(sec).padStart(2, "0")}` : `${m}:${String(sec).padStart(2, "0")}`;
  };

  function tick(el, list, ctx) {
    const now = Date.now() / 1000;
    for (const t of list) {
      const left = t.done ? 0 : t.end - now;
      const frac = t.done ? 1 : Math.min(1, Math.max(0, (now - t.start) / (t.end - t.start)));
      el.querySelectorAll(`[data-t="${t.id}"]`).forEach((node) => {
        const time = node.querySelector(".tm-time");
        if (time) time.textContent = t.done || left <= 0 ? ctx.t("done") : clock(left);
        const arc = node.querySelector(".tm-arc");
        if (arc) arc.setAttribute("stroke-dasharray", `${(C * frac).toFixed(1)} ${C.toFixed(1)}`);
        const bar = node.querySelector(".tm-bar i");
        if (bar) bar.style.transform = `scaleX(${frac.toFixed(4)})`;
        node.classList.toggle("ring", t.done || left <= 0);
      });
    }
  }

  const impl = {
    headline(d, ctx) {
      const list = rows(d, ctx);
      if (!list.length) return "";
      const first = list[0];
      if (first.done) return { text: ctx.t("say_done", { name: first.label || ctx.t("unnamed") }), tone: "warn" };
      return { text: ctx.t("say_left", { name: first.label || ctx.t("unnamed"), time: clock(first.end - Date.now() / 1000) }) };
    },
    render(el, d, ctx) {
      impl.destroy(el);
      const list = rows(d, ctx);
      if (!list.length) { el.innerHTML = `${ctx.head({ icon: "timer", label: ctx.t("label") })}${ctx.empty(ctx.t("none"))}`; return; }
      const [main, ...rest] = list;
      el.innerHTML = `${ctx.head({ icon: "timer", label: ctx.t("label"), chip: list.length > 1 ? ctx.count("count", list.length) : "", live: !main.done, state: main.done ? "warn" : "" })}
        <div class="tm-main" data-t="${ctx.esc(main.id)}">
          <svg class="tm-ring" viewBox="0 0 120 120" aria-hidden="true"><circle class="tm-track" cx="60" cy="60" r="52"/><circle class="tm-arc" cx="60" cy="60" r="52" stroke-dasharray="0 ${C.toFixed(1)}"/></svg>
          <span class="tm-center"><b class="tm-time mono" aria-live="off"></b><small>${ctx.esc(main.label || ctx.t("unnamed"))}</small></span>
        </div>
        ${rest.length ? `<ul class="tm-list wk-more" role="list">${rest.map((t) => `<li data-t="${ctx.esc(t.id)}"><span>${ctx.esc(t.label || ctx.t("unnamed"))}</span><b class="tm-time mono"></b><span class="tm-bar"><i></i></span></li>`).join("")}</ul>` : ""}`;
      tick(el, list, ctx);
      el._tmTimer = setInterval(() => { if (!ctx.resting(el)) tick(el, list, ctx); }, 1000);
    },
    destroy(el) { if (el._tmTimer) { clearInterval(el._tmTimer); el._tmTimer = null; } },
  };
  NuxivaDesk.register("timers", impl);
})();
