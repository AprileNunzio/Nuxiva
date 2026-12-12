(() => {
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><path d="M18 8h28M18 56h28M20 8c0 14 12 16 12 24S20 42 20 56M44 8c0 14-12 16-12 24s12 10 12 24"/></svg>';
  

  function build(T, scene) {
    const g = new T.Group();
    const glass = new T.MeshStandardMaterial({ color: 0xe2e8f0, transparent: true, opacity: 0.28, roughness: 0.1, side: T.DoubleSide });
    const top = new T.Mesh(new T.ConeGeometry(0.8, 1.2, 28, 1, true), glass); top.position.y = 0.6; top.rotation.x = Math.PI;
    const bot = new T.Mesh(new T.ConeGeometry(0.8, 1.2, 28, 1, true), glass); bot.position.y = -0.6;
    const wood = new T.MeshStandardMaterial({ color: 0x92400e, roughness: 0.7 });
    const cap1 = new T.Mesh(new T.CylinderGeometry(0.95, 0.95, 0.12, 28), wood); cap1.position.y = 1.25;
    const cap2 = cap1.clone(); cap2.position.y = -1.25;
    const sand = new T.MeshStandardMaterial({ color: 0xfbbf24, emissive: 0x92400e, emissiveIntensity: 0.5 });
    const upper = new T.Mesh(new T.ConeGeometry(0.7, 1.0, 24), sand); upper.rotation.x = Math.PI;
    const lower = new T.Mesh(new T.ConeGeometry(0.7, 1.0, 24), sand);
    const stream = new T.Mesh(new T.CylinderGeometry(0.03, 0.03, 1.1, 8), sand);
    const halo = window.NuxivaWidget3D.glow(T, 0xfbbf24, 4);
    g.add(top, bot, cap1, cap2, upper, lower, stream, halo);
    g.scale.setScalar(0.85);
    scene.add(g);
    return {
      tick(t, st, dt) {
        const total = st.total > 0 ? st.total : 1;
        const left = st.endsAt ? Math.max(0, (st.endsAt - Date.now()) / 1000) : (st.remaining || 0);
        const f = Math.max(0, Math.min(1, left / total));
        upper.scale.set(Math.max(0.05, f), Math.max(0.02, f), Math.max(0.05, f)); upper.position.y = 0.2 + f * 0.5;
        lower.scale.set(Math.max(0.05, 1 - f), Math.max(0.02, 1 - f), Math.max(0.05, 1 - f)); lower.position.y = -1.1 + (1 - f) * 0.5;
        stream.visible = f > 0.01 && f < 1;
        halo.material.opacity = left > 0 ? 0.12 : 0.3 + Math.sin(t * 6) * 0.15;
        if (st.line) { const s = Math.ceil(left); st.line.textContent = left > 0 ? `${Math.floor(s / 60)}:${String(s % 60).padStart(2, "0")}` : st.done; }
        g.rotation.y = Math.sin(t * 0.6) * 0.4;
      },
    };
  }

  const refs = new WeakMap();
  function frame(el, ctx, flat, html) {
    let r = refs.get(el);
    if (!r || !el.contains(r.stage)) {
      el.innerHTML = html;
      r = { stage: el.querySelector(".x3d-stage"), line: el.querySelector(".x3d-line"), view: null, last: {} };
      refs.set(el, r);
      window.NuxivaWidget3D.mount(r.stage, build).then((view) => {
        if (!view) { r.stage.classList.add("flat"); r.stage.insertAdjacentHTML("afterbegin", flat); return; }
        r.view = view;
        view.update(r.last);
      });
    }
    return r;
  }

  NuxivaDesk.register("timer_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const remaining = Math.max(0, ctx.num(data.remaining) ?? 0);
      const total = Math.max(1, ctx.num(data.total) ?? remaining);
      const label = ctx.str(data.label, 40) || ctx.t("timer");
      const r = frame(el, ctx, FLAT, `${ctx.head({ icon: "timer", label: ctx.t("label"), title: label })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { remaining, total, endsAt: Date.now() + remaining * 1000, line: r.line, done: ctx.t("done") };
      if (r.view) r.view.update(r.last);
      else r.line.textContent = `${Math.floor(remaining / 60)}:${String(Math.round(remaining % 60)).padStart(2, "0")}`;
      el.dataset.x3d = "on";
    },
  });
})();
