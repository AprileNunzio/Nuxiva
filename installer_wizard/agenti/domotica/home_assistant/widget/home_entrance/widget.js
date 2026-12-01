(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ICON = { door: "door", window: "home", garage: "car", lock: "unlock" };
  const ID = /^(binary_sensor|lock|cover)\.[a-z0-9_]{1,80}$/;
  const lock = (id) => fetch("/api/home/control", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ entity_id: id, service: "lock" }) }).then((r) => r.ok).catch(() => false);

  function rows(d, ctx) {
    return ctx.arr(obj(d).items, 12).map(obj).map((x) => ({ id: ctx.str(x.id, 90), name: ctx.str(x.name, 40), kind: Object.hasOwn(ICON, x.kind) ? x.kind : "door",
      area: ctx.str(x.area, 40), since: ctx.stamp(x.since), canLock: x.can_lock === true, jammed: x.jammed === true })).filter((x) => ID.test(x.id));
  }

  NuxivaDesk.register("home_entrance", {
    headline(d, ctx) {
      const list = rows(d, ctx);
      if (!list.length) return "";
      const locks = list.filter((x) => x.kind === "lock").length;
      const tone = obj(d).level === "alert" ? "bad" : "warn";
      return locks ? { text: ctx.count("say_locks", locks), tone } : { text: ctx.count("say_open", list.length), tone };
    },
    render(el, d, ctx) {
      const list = rows(d, ctx);
      const alert = obj(d).level === "alert";
      const head = ctx.head({ icon: "door", label: ctx.t("label"), chip: list.length ? ctx.count("open", list.length) : "", live: alert, state: alert ? "bad" : "warn" });
      if (!list.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      el.innerHTML = `${head}
        ${obj(d).nobody === true ? `<div class="he-flag">${ctx.icon("shield")}<span>${ctx.esc(ctx.t("nobody"))}</span></div>` : ""}
        <ul class="he-list" role="list">${list.map((x, i) => `<li class="he-item ${x.kind}${x.jammed ? " jam" : ""}" style="--i:${i}">
          <span class="he-ic">${ctx.icon(ICON[x.kind])}</span>
          <span class="he-txt"><b>${ctx.esc(x.name)}</b><small>${ctx.esc([x.jammed ? ctx.t("jammed") : ctx.t(`k_${x.kind}`), x.area, x.since ? ctx.ago(x.since) : ""].filter(Boolean).join(" · "))}</small></span>
          ${x.canLock ? `<button type="button" class="wk-btn primary" data-id="${ctx.esc(x.id)}">${ctx.icon("lock")}${ctx.esc(ctx.t("lock"))}</button>` : ""}
        </li>`).join("")}</ul>`;
      el.onclick = (e) => {
        const b = e.target.closest("button[data-id]");
        if (!b || !ID.test(b.dataset.id)) return;
        e.stopPropagation();
        b.disabled = true;
        lock(b.dataset.id).then((ok) => { b.disabled = ok; b.classList.toggle("done", ok); });
      };
    },
  });
})();
