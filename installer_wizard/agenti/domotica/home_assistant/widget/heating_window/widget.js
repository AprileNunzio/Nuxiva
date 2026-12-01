(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^climate\.[a-z0-9_]{1,80}$/;

  function view(d, ctx) {
    return ctx.arr(obj(d).rooms, 6).map(obj).map((r) => ({ area: ctx.str(r.area, 40), climate: ctx.str(r.climate, 90), mode: r.mode === "cool" ? "cool" : "heat",
      current: ctx.num(r.current), target: ctx.num(r.target), canOff: r.can_off === true, since: ctx.stamp(r.since),
      openings: ctx.arr(r.openings, 4).map(obj).map((o) => ctx.str(o.name, 40)).filter(Boolean) })).filter((r) => r.area && ID.test(r.climate));
  }

  NuxivaDesk.register("heating_window", {
    headline(d, ctx) {
      const r = view(d, ctx)[0];
      return r ? { text: ctx.t(`say_${r.mode}`, { area: r.area }), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const rooms = view(d, ctx);
      if (!rooms.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="hw-rooms" role="list">${rooms.map((r, i) => `<li class="hw-room ${r.mode}" style="--i:${i}">
          <span class="hw-anim" aria-hidden="true"><span class="hw-win"><i></i></span><span class="hw-flow"><b></b><b></b><b></b></span></span>
          <span class="hw-text"><b>${ctx.esc(r.area)}</b><small>${ctx.esc([r.openings.join(", "), r.since ? ctx.ago(r.since) : ""].filter(Boolean).join(" · "))}</small>
            ${r.current !== null ? `<small class="mono wk-more">${ctx.esc(ctx.t("temps", { now: ctx.fmt(r.current), target: r.target !== null ? ctx.fmt(r.target) : "—" }))}</small>` : ""}</span>
          ${r.canOff ? `<button type="button" class="wk-btn hw-off" data-id="${ctx.esc(r.climate)}">${ctx.esc(ctx.t("off"))}</button>` : ""}
        </li>`).join("")}</ul>`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        b.disabled = true;
        fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: b.dataset.id, service: "turn_off" }) })
          .then((r) => r.ok).catch(() => false).then((ok) => { b.classList.toggle("done", ok); b.disabled = ok; b.textContent = ctx.t(ok ? "done" : "retry"); });
      };
    },
  });
})();
