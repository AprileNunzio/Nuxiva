(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^(light|media_player|fan|climate)\.[a-z0-9_]{1,80}$/;
  const ICONS = { light: "light", media_player: "video", fan: "wind", climate: "therm" };

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 10).map(obj).map((x) => ({ id: ctx.str(x.id, 90), name: ctx.str(x.name, 40), kind: Object.hasOwn(ICONS, x.kind) ? x.kind : "light", canOff: x.can_off === true })).filter((x) => ID.test(x.id) && x.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0), left: ctx.stamp(data.left) };
  }

  const off = (id) => fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: id, service: "turn_off" }) }).then((r) => r.ok).catch(() => false);

  NuxivaDesk.register("left_on", {
    headline(d, ctx) {
      const { items, more } = view(d, ctx);
      return items.length ? { text: ctx.count("say", items.length + more), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const { items, more, left } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      const can = items.filter((x) => x.canOff);
      el.innerHTML = `<p class="lo-lead">${ctx.esc(left ? ctx.t("left", { ago: ctx.ago(left) }) : ctx.t("nobody"))}</p>
        <ul class="lo-list" role="list">${items.map((x, i) => `<li style="--i:${i}">${ctx.icon(ICONS[x.kind])}<span>${ctx.esc(x.name)}</span></li>`).join("")}</ul>
        ${more ? `<p class="lo-foot">${ctx.esc(ctx.count("more", more))}</p>` : ""}
        ${can.length ? `<button type="button" class="wk-btn lo-all">${ctx.icon("close")}${ctx.esc(ctx.t("all_off"))}</button>` : ""}`;
      const btn = el.querySelector(".lo-all");
      if (!btn) return;
      btn.onclick = (e) => {
        e.stopPropagation();
        btn.disabled = true;
        Promise.all(can.map((x) => off(x.id))).then((res) => {
          const ok = res.every(Boolean);
          btn.disabled = ok;
          btn.classList.toggle("done", ok);
          btn.lastChild.textContent = ctx.t(ok ? "done" : "partial");
        });
      };
    },
  });
})();
