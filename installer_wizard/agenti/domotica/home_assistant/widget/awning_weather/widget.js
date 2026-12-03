(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^cover\.[a-z0-9_]{1,80}$/;

  function view(d, ctx) {
    const data = obj(d);
    return { risk: data.level === "wind" ? "wind" : "rain", items: ctx.arr(data.items, 6).map(obj).map((x) => ({ id: ctx.str(x.id, 90), name: ctx.str(x.name, 40), canClose: x.can_close === true })).filter((x) => ID.test(x.id) && x.name) };
  }

  NuxivaDesk.register("awning_weather", {
    headline(d, ctx) {
      const { risk, items } = view(d, ctx);
      return items.length ? { text: ctx.t(`say_${risk}`, { name: items[0].name }), tone: "warn" } : "";
    },
    render(el, d, ctx) {
      const { risk, items } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<div class="aw-hero ${risk}"><span class="aw-scene" aria-hidden="true"><b class="aw-canvas"></b>${ctx.icon(risk === "wind" ? "wind" : "rain")}</span>
          <span class="aw-text"><b>${ctx.esc(ctx.t(`title_${risk}`))}</b><small>${ctx.esc(items.map((x) => x.name).join(", "))}</small></span></div>
        <div class="aw-actions">${items.filter((x) => x.canClose).map((x) => `<button type="button" class="wk-btn" data-id="${ctx.esc(x.id)}">${ctx.esc(ctx.t("close", { name: x.name }))}</button>`).join("")}</div>`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        b.disabled = true;
        fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: b.dataset.id, service: "close_cover" }) })
          .then((r) => r.ok).catch(() => false).then((ok) => { b.disabled = ok; b.classList.toggle("done", ok); if (ok) b.textContent = ctx.t("closing"); });
      };
    },
  });
})();
