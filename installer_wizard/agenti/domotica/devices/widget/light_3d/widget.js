(() => {
  const HEX = /^#?([0-9a-f]{6})$/i;
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><path d="M22 40c-6-4-8-9-8-14a18 18 0 0136 0c0 5-2 10-8 14v6H22z"/><path d="M24 54h16"/></svg>';

  function build(T, scene) {
    const g = new T.Group();
    const glass = new T.MeshStandardMaterial({ color: 0xfff4d6, emissive: 0xffc857, emissiveIntensity: 0, roughness: 0.2, transparent: true, opacity: 0.92 });
    const bulb = new T.Mesh(new T.SphereGeometry(0.7, 28, 20), glass);
    bulb.position.y = 0.55;
    const neck = new T.Mesh(new T.CylinderGeometry(0.34, 0.4, 0.45, 20), new T.MeshStandardMaterial({ color: 0xb6bfcc, metalness: 0.7, roughness: 0.3 }));
    neck.position.y = -0.1;
    const screwMat = new T.MeshStandardMaterial({ color: 0x8b95a5, metalness: 0.8, roughness: 0.35 });
    for (let i = 0; i < 3; i++) { const s = new T.Mesh(new T.TorusGeometry(0.34, 0.03, 8, 20), screwMat); s.rotation.x = Math.PI / 2; s.position.y = -0.2 - i * 0.1; g.add(s); }
    const halo = new T.Mesh(new T.SphereGeometry(1.3, 24, 16), new T.MeshBasicMaterial({ color: 0xffc857, transparent: true, opacity: 0, depthWrite: false }));
    halo.position.y = 0.55;
    const light = new T.PointLight(0xffc857, 0, 8);
    light.position.set(0, 0.55, 0.8);
    g.add(bulb, neck, halo, light);
    g.position.y = -0.15;
    scene.add(g);
    let lit = 0, tint = new T.Color(0xffc857);
    return {
      tick(t, st, dt) {
        const target = st.on ? Math.max(0.15, Math.min(1, (st.level ?? 100) / 100)) : 0;
        lit += (target - lit) * Math.min(1, dt * 6);
        const want = new T.Color(st.color || 0xffc857);
        tint.lerp(want, Math.min(1, dt * 5));
        glass.emissive.copy(tint); glass.emissiveIntensity = lit * 1.6;
        halo.material.color.copy(tint); halo.material.opacity = lit * 0.18;
        light.color.copy(tint); light.intensity = lit * 4;
        g.rotation.y = Math.sin(t * 0.5) * 0.3;
        g.position.y = -0.15 + Math.sin(t * 1.2) * 0.03;
      },
    };
  }

  const refs = new WeakMap();
  function frame(el, ctx, key, flat, html) {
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

  NuxivaDesk.register("light_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const on = data.on === true;
      const level = Math.max(0, Math.min(100, Math.round(ctx.num(data.level) ?? 100)));
      const m = HEX.exec(ctx.str(data.color, 7)), color = m ? parseInt(m[1], 16) : 0xffc857;
      const name = ctx.str(data.name, 40) || ctx.t("light");
      const r = frame(el, ctx, "light", FLAT, `${ctx.head({ icon: "light", label: ctx.t("label"), title: name })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { on, level, color };
      if (r.view) r.view.update(r.last);
      r.line.textContent = on ? `${ctx.t("on")} · ${level}%` : ctx.t("off");
      el.dataset.x3d = on ? "on" : "off";
    },
  });
})();
