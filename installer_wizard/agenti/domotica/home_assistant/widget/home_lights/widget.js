(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^(light|scene)\.[a-z0-9_]{1,80}$/;
  const expanded = new Set();
  const control = (id, service) => fetch("/api/home/control", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ entity_id: id, service }),
  }).then((r) => r.ok).catch(() => false);

  function view(d, ctx) {
    const data = obj(d);
    const rooms = ctx.arr(data.rooms, 8).map(obj).map((r) => ({
      area: ctx.str(r.area, 40) || ctx.t("other_area"),
      occupied: r.occupied === true,
      sensed: r.sensed === true,
      lights: ctx.arr(r.lights, 12).map(obj).map((l) => ({
        id: ctx.str(l.id, 90),
        name: ctx.str(l.name, 40),
        on: l.on === true,
        level: ctx.num(l.level),
      })).filter((l) => ID.test(l.id)),
    })).filter((r) => r.lights.length);
    const scenes = ctx.arr(data.scenes, 6).map(obj).map((s) => ({
      id: ctx.str(s.id, 90),
      name: ctx.str(s.name, 40),
    })).filter((s) => ID.test(s.id) && s.name);
    return { rooms, scenes };
  }

  const onCount = (lights) => lights.filter((l) => l.on).length;
  const count = (rooms) => rooms.reduce((n, r) => n + onCount(r.lights), 0);
  const avgLevel = (lights) => {
    const active = lights.filter((l) => l.on);
    if (!active.length) return 0;
    return Math.round(active.reduce((sum, l) => sum + (l.level ?? 100), 0) / active.length);
  };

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
      if (!rooms.length) {
        el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`;
        return;
      }
      const allOnIds = rooms.flatMap((r) => r.lights.filter((l) => l.on).map((l) => l.id));
      const summary = `<div class="hl-summary">
        <div class="hl-metric">
          <span class="hl-orb" aria-hidden="true"></span>
          <div class="hl-metric-copy">
            <strong>${ctx.esc(ctx.count("on", n))}</strong>
            <small>${ctx.esc(ctx.count("rooms", rooms.length))}</small>
          </div>
        </div>
        ${allOnIds.length ? `<button type="button" class="hl-master" data-group="${ctx.esc(allOnIds.join(","))}">${ctx.esc(ctx.t("all_off"))}</button>` : ""}
      </div>`;

      const cards = `<div class="hl-grid">${rooms.map((r, i) => {
        const activeCount = onCount(r.lights);
        const avg = avgLevel(r.lights);
        const isOpen = expanded.has(r.area) || rooms.length <= 2;
        const roomOnIds = r.lights.filter((l) => l.on).map((l) => l.id);
        const activeNames = r.lights.filter((l) => l.on).slice(0, 3).map((l) => l.name).join(" · ");
        return `<article class="hl-card${activeCount ? " is-lit" : ""}${r.sensed && !r.occupied ? " empty" : ""}${isOpen ? " is-open" : ""}" style="--i:${i};--lv:${avg / 100}">
          <div class="hl-card-head">
            <button type="button" class="hl-toggle" data-area="${ctx.esc(r.area)}" aria-expanded="${isOpen}">
              <span class="hl-dot" aria-hidden="true"></span>
              <span class="hl-room-meta">
                <b>${ctx.esc(r.area)}</b>
                <small>${activeCount}/${r.lights.length}${r.sensed ? ` · ${ctx.esc(ctx.t(r.occupied ? "busy" : "free"))}` : ""}</small>
              </span>
            </button>
            ${roomOnIds.length ? `<button type="button" class="hl-room-off" data-group="${ctx.esc(roomOnIds.join(","))}" title="${ctx.esc(ctx.t("room_off"))}">${ctx.esc(ctx.t("room_off"))}</button>` : ""}
          </div>
          <div class="hl-meter" aria-hidden="true"><i style="width:${avg}%"></i></div>
          ${!isOpen && activeNames ? `<p class="hl-preview">${ctx.esc(activeNames)}</p>` : ""}
          <div class="hl-pills"${isOpen ? "" : " hidden"}>${r.lights.map((l) => `<button type="button" class="hl-pill${l.on ? " on" : ""}" data-id="${ctx.esc(l.id)}" aria-pressed="${l.on}" style="--lv:${l.on ? (l.level ?? 100) / 100 : 0}">
            <i aria-hidden="true"></i><span>${ctx.esc(l.name)}</span>${l.on && l.level !== null ? `<small class="mono">${Math.round(l.level)}%</small>` : ""}
          </button>`).join("")}</div>
        </article>`;
      }).join("")}</div>`;

      const sceneRow = scenes.length
        ? `<div class="hl-scenes wk-more">${scenes.map((s) => `<button type="button" class="wk-btn" data-id="${ctx.esc(s.id)}">${ctx.icon("sparkle")}${ctx.esc(s.name)}</button>`).join("")}</div>`
        : "";

      el.innerHTML = `${head}${summary}${cards}${sceneRow}`;
      el.onclick = (e) => {
        const toggleBtn = e.target.closest("button[data-area]");
        if (toggleBtn) {
          e.stopPropagation();
          const area = toggleBtn.dataset.area;
          if (expanded.has(area)) expanded.delete(area);
          else expanded.add(area);
          this.render(el, d, ctx);
          return;
        }
        const groupBtn = e.target.closest("button[data-group]");
        if (groupBtn) {
          e.stopPropagation();
          const ids = String(groupBtn.dataset.group || "").split(",").filter((id) => ID.test(id));
          if (!ids.length) return;
          groupBtn.disabled = true;
          Promise.all(ids.map((id) => control(id, "turn_off"))).then(() => { groupBtn.disabled = false; });
          return;
        }
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        const scene = b.dataset.id.startsWith("scene.");
        const wasOn = b.classList.contains("on");
        b.disabled = true;
        if (!scene) {
          b.classList.toggle("on", !wasOn);
          b.setAttribute("aria-pressed", String(!wasOn));
        }
        control(b.dataset.id, scene ? "turn_on" : wasOn ? "turn_off" : "turn_on").then((ok) => {
          b.disabled = false;
          if (!ok && !scene) {
            b.classList.toggle("on", wasOn);
            b.setAttribute("aria-pressed", String(wasOn));
          }
          if (scene) b.classList.toggle("done", ok);
        });
      };
    },
  });
})();
