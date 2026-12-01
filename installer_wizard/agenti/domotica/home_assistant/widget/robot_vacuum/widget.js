(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const STATES = new Set(["cleaning", "returning", "error", "paused"]);
  const ID = /^vacuum\.[a-z0-9_]{1,80}$/;

  function view(d, ctx) {
    return ctx.arr(obj(d).items, 3).map(obj).map((x) => ({ id: ctx.str(x.id, 90), name: ctx.str(x.name, 40), state: STATES.has(x.state) ? x.state : "paused",
      battery: ctx.num(x.battery), since: ctx.stamp(x.since), fan: ctx.str(x.fan, 24), canDock: x.can_dock === true })).filter((x) => ID.test(x.id) && x.name);
  }

  NuxivaDesk.register("robot_vacuum", {
    headline(d, ctx) {
      const x = view(d, ctx)[0];
      return x ? { text: ctx.t(`say_${x.state}`, { name: x.name }), tone: x.state === "error" ? "warn" : "" } : "";
    },
    render(el, d, ctx) {
      const items = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="rv-list" role="list">${items.map((x) => `<li class="rv-item ${x.state}">
          <span class="rv-stage" aria-hidden="true"><span class="rv-bot"><i></i></span></span>
          <span class="rv-text"><b>${ctx.esc(x.name)}</b><small>${ctx.esc([ctx.t(`st_${x.state}`), x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small>
            <small class="mono wk-more">${ctx.esc([x.battery !== null ? ctx.t("battery", { n: Math.round(x.battery) }) : "", x.fan].filter(Boolean).join(" · "))}</small></span>
          ${x.canDock ? `<button type="button" class="wk-btn" data-id="${ctx.esc(x.id)}">${ctx.icon("home")}${ctx.esc(ctx.t("dock"))}</button>` : ""}
        </li>`).join("")}</ul>`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        b.disabled = true;
        fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: b.dataset.id, service: "return_to_base" }) })
          .then((r) => r.ok).catch(() => false).then((ok) => { b.disabled = ok; b.classList.toggle("done", ok); b.lastChild.textContent = ctx.t(ok ? "sent" : "retry"); });
      };
    },
  });
})();
