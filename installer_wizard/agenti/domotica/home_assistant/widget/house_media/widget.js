(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^media_player\.[a-z0-9_]{1,80}$/;

  function view(d, ctx) {
    const data = obj(d);
    const items = ctx.arr(data.items, 4).map(obj).map((x) => ({ id: ctx.str(x.id, 90), name: ctx.str(x.name, 40), area: ctx.str(x.area, 40), title: ctx.str(x.title, 80),
      artist: ctx.str(x.artist, 60), app: ctx.str(x.app, 30), volume: ctx.num(x.volume), muted: x.muted === true, canPause: x.can_pause === true })).filter((x) => ID.test(x.id) && x.name);
    return { items, more: Math.max(0, ctx.num(data.more) ?? 0) };
  }

  NuxivaDesk.register("house_media", {
    headline(d, ctx) {
      const { items, more } = view(d, ctx);
      if (!items.length) return "";
      const x = items[0];
      return items.length + more > 1 ? ctx.count("say_many", items.length + more) : ctx.t(x.title ? "say_one" : "say_bare", { title: x.title, where: x.area || x.name });
    },
    render(el, d, ctx) {
      const { items } = view(d, ctx);
      if (!items.length) { el.innerHTML = ctx.empty(ctx.t("none")); return; }
      el.innerHTML = `<ul class="hm-list" role="list">${items.map((x, i) => `<li class="hm-item" style="--i:${i}">
          <span class="hm-eq${x.muted ? " muted" : ""}" aria-hidden="true"><b></b><b></b><b></b><b></b></span>
          <span class="hm-text"><b>${ctx.esc(x.title || x.app || ctx.t("playing"))}</b><small>${ctx.esc([x.artist, x.area || x.name].filter(Boolean).join(" · "))}</small>
            <small class="mono wk-more">${ctx.esc([x.name, x.app, x.muted ? ctx.t("muted") : x.volume !== null ? `${Math.round(x.volume)}%` : ""].filter(Boolean).join(" · "))}</small></span>
          ${x.canPause ? `<button type="button" class="wk-btn hm-pause" data-id="${ctx.esc(x.id)}" aria-label="${ctx.esc(ctx.t("pause"))}">${ctx.icon("stop")}</button>` : ""}
        </li>`).join("")}</ul>`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        b.disabled = true;
        fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: b.dataset.id, service: "media_pause" }) })
          .then((r) => r.ok).catch(() => false).then((ok) => { b.disabled = ok; b.classList.toggle("done", ok); });
      };
    },
  });
})();
