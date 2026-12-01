(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^(light|scene)\.[a-z0-9_]{1,80}$/;
  const control = (id, service) => fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: id, service }) }).then((r) => r.ok).catch(() => false);

  function view(d, ctx) {
    const data = obj(d);
    const rooms = ctx.arr(data.rooms, 8).map(obj).map((r) => ({ area: ctx.str(r.area, 40), occupied: r.occupied === true, sensed: r.sensed === true,
      lights: ctx.arr(r.lights, 8).map(obj).map((l) => ({ id: ctx.str(l.id, 90), name: ctx.str(l.name, 40), on: l.on === true, level: ctx.num(l.level) })).filter((l) => ID.test(l.id)) })).filter((r) => r.lights.length);
    const scenes = ctx.arr(data.scenes, 6).map(obj).map((s) => ({ id: ctx.str(s.id, 90), name: ctx.str(s.name, 40) })).filter((s) => ID.test(s.id) && s.name);
    return { rooms, scenes };
  }

  const count = (rooms) => rooms.reduce((n, r) => n + r.lights.filter((l) => l.on).length, 0);

  NuxivaDesk.register("home_lights", {
    headline(d, ctx) {
      const { rooms } = view(d, ctx);
      const n = count(rooms);
      if (!n) return "";
      const empty = rooms.filter((r) => r.sensed && !r.occupied).length;
      return empty ? { text: ctx.count("say_waste", empty), tone: "warn" } : { text: ctx.count("say_on", n) };
    },
    render(el, d, ctx) {
      const { rooms, scenes } = view(d, ctx);
      const n = count(rooms);
      const head = ctx.head({ icon: "light", label: ctx.t("label"), chip: n ? ctx.count("on", n) : "", live: n > 0 });
      if (!rooms.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}
        <ul class="hl-rooms" role="list">${rooms.map((r, i) => `<li class="hl-room${r.sensed && !r.occupied ? " empty" : ""}" style="--i:${i}">
          <span class="hl-area"><b>${ctx.esc(r.area)}</b>${r.sensed ? `<small>${ctx.esc(ctx.t(r.occupied ? "busy" : "free"))}</small>` : ""}</span>
          <span class="hl-pills">${r.lights.map((l) => `<button type="button" class="hl-pill${l.on ? " on" : ""}" data-id="${ctx.esc(l.id)}" aria-pressed="${l.on}" style="--lv:${l.on ? (l.level ?? 100) / 100 : 0}">
            <i aria-hidden="true"></i><span>${ctx.esc(l.name)}</span>${l.on && l.level !== null ? `<small class="mono wk-more">${Math.round(l.level)}%</small>` : ""}</button>`).join("")}</span>
        </li>`).join("")}</ul>
        ${scenes.length ? `<div class="hl-scenes wk-more">${scenes.map((s) => `<button type="button" class="wk-btn" data-id="${ctx.esc(s.id)}">${ctx.icon("sparkle")}${ctx.esc(s.name)}</button>`).join("")}</div>` : ""}`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        const scene = b.dataset.id.startsWith("scene.");
        const wasOn = b.classList.contains("on");
        b.disabled = true;
        if (!scene) { b.classList.toggle("on", !wasOn); b.setAttribute("aria-pressed", String(!wasOn)); }
        control(b.dataset.id, scene ? "turn_on" : wasOn ? "turn_off" : "turn_on").then((ok) => {
          b.disabled = false;
          if (!ok && !scene) { b.classList.toggle("on", wasOn); b.setAttribute("aria-pressed", String(wasOn)); }
          if (scene) b.classList.toggle("done", ok);
        });
      };
    },
  });
})();
