(() => {
  const obj = (v) => (v && typeof v === "object" ? v : {});
  const ID = /^[A-Za-z0-9_-]{1,64}$/;

  function model(d, ctx) {
    const o = obj(d);
    return {
      cams: ctx.arr(o.cameras, 8).map(obj).map((c) => ({ id: ctx.str(c.id, 64), name: ctx.str(c.name, 60), rec: c.recording === true, engine: ctx.str(c.engine, 20) })).filter((c) => ID.test(c.id) && c.name),
      events: ctx.arr(o.events, 3).map(obj).map((e) => ({ at: ctx.stamp(e.at), text: ctx.str(e.text, 140) })).filter((e) => e.text),
      free: ctx.num(o.free_gb),
      rec: ctx.num(o.recording) || 0,
    };
  }

  NuxivaDesk.register("nvr_overview", {
    headline(d, ctx) {
      const m = model(d, ctx);
      return m.cams.length ? { text: ctx.count("say_rec", m.rec), tone: m.rec ? "ok" : "" } : "";
    },
    render(el, d, ctx) {
      const m = model(d, ctx);
      const head = ctx.head({ icon: "video", label: ctx.t("label"), chip: ctx.count("rec", m.rec), live: m.rec > 0, state: m.rec ? "ok" : "" });
      if (!m.cams.length) { el.innerHTML = `${head}${ctx.empty(ctx.t("none"))}`; return; }
      const rows = m.cams.map((c, i) => `<li class="nv-cam${c.engine === "failed" ? " bad" : ""}" style="--i:${i}"><span class="nv-dot${c.rec ? " on" : ""}"></span><b>${ctx.esc(c.name)}</b><em>${ctx.esc(ctx.t(c.rec ? "s_rec" : "s_off"))}</em></li>`).join("");
      const ev = m.events.map((e) => `<li class="nv-ev"><small>${ctx.esc(e.text)}</small><em>${e.at ? ctx.esc(ctx.ago(e.at)) : ""}</em></li>`).join("");
      const free = m.free === null ? "" : `<p class="nv-free">${ctx.esc(ctx.t("free", { n: m.free }))}</p>`;
      el.innerHTML = `${head}<ul class="nv-list" role="list">${rows}</ul>${ev ? `<ul class="nv-events" role="list">${ev}</ul>` : ""}${free}`;
    },
  });
})();
