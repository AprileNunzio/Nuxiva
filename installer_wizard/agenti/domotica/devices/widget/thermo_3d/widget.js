(() => {
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="26" y="8" width="12" height="36" rx="6"/><circle cx="32" cy="48" r="9"/></svg>';
  

  function build(T, scene) {
    const g = new T.Group();
    const glass = new T.MeshStandardMaterial({ color: 0xe2e8f0, transparent: true, opacity: 0.35, roughness: 0.1 });
    const tube = new T.Mesh(new T.CylinderGeometry(0.22, 0.22, 2.2, 20), glass);
    const bulbG = new T.Mesh(new T.SphereGeometry(0.42, 22, 16), glass); bulbG.position.y = -1.2;
    const liq = new T.MeshStandardMaterial({ color: 0xef4444, emissive: 0x7f1d1d, emissiveIntensity: 0.6 });
    const bulb = new T.Mesh(new T.SphereGeometry(0.34, 22, 16), liq); bulb.position.y = -1.2;
    const col = new T.Mesh(new T.CylinderGeometry(0.1, 0.1, 1, 16), liq);
    const tickMat = new T.MeshBasicMaterial({ color: 0x94a3b8 });
    for (let i = 0; i <= 8; i++) { const m = new T.Mesh(new T.BoxGeometry(i % 2 ? 0.14 : 0.24, 0.025, 0.02), tickMat); m.position.set(0.38, -0.9 + i * 0.25, 0); g.add(m); }
    const halo = window.NuxivaWidget3D.glow(T, 0xef4444, 3.5);
    halo.position.y = -1.2;
    g.add(tube, bulbG, bulb, col, halo);
    g.position.y = 0.1; g.scale.setScalar(0.85);
    scene.add(g);
    const cold = new T.Color(0x38bdf8), warm = new T.Color(0xfbbf24), hot = new T.Color(0xef4444), c = new T.Color();
    let level = 0.5;
    return {
      tick(t, st, dt) {
        const temp = Number.isFinite(st.temp) ? st.temp : 20;
        const want = Math.max(0.05, Math.min(1, (temp + 10) / 50));
        level += (want - level) * Math.min(1, dt * 3);
        const h = level * 2.0;
        col.scale.y = h; col.position.y = -1.0 + h / 2;
        if (want < 0.5) c.copy(cold).lerp(warm, want / 0.5); else c.copy(warm).lerp(hot, (want - 0.5) / 0.5);
        liq.color.copy(c); liq.emissive.copy(c).multiplyScalar(0.4);
        halo.material.color.copy(c); halo.material.opacity = 0.2 + Math.sin(t * 2) * 0.05;
        g.rotation.y = Math.sin(t * 0.5) * 0.4;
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

  NuxivaDesk.register("thermo_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const temp = ctx.num(data.temp);
      const name = ctx.str(data.name, 40) || ctx.t("room");
      const r = frame(el, ctx, FLAT, `${ctx.head({ icon: "temp", label: ctx.t("label"), title: name })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { temp };
      if (r.view) r.view.update(r.last);
      r.line.textContent = temp === null || temp === undefined ? ctx.t("unknown") : `${Math.round(temp * 10) / 10}°`;
      el.dataset.x3d = "on";
    },
  });
})();
