(() => {
  const MODES = ["off", "cool", "heat", "fan"];
  const TINT = { off: 0x64748b, cool: 0x38bdf8, heat: 0xfb923c, fan: 0xa7f3d0 };
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="6" y="14" width="52" height="20" rx="5"/><path d="M14 42c4 4 4 8 0 12M30 42c4 4 4 8 0 12M46 42c4 4 4 8 0 12"/></svg>';

  function build(T, scene) {
    const g = new T.Group();
    const body = new T.Mesh(new T.BoxGeometry(3.2, 1, 0.9), new T.MeshStandardMaterial({ color: 0xf1f5f9, roughness: 0.4 }));
    const slot = new T.Mesh(new T.BoxGeometry(2.9, 0.12, 0.2), new T.MeshBasicMaterial({ color: 0x0f172a }));
    slot.position.set(0, -0.38, 0.4);
    const louver = new T.Mesh(new T.BoxGeometry(2.8, 0.05, 0.3), new T.MeshStandardMaterial({ color: 0xcbd5e1 }));
    louver.position.set(0, -0.42, 0.45);
    const led = new T.Mesh(new T.CircleGeometry(0.06, 16), new T.MeshBasicMaterial({ color: TINT.off }));
    led.position.set(1.35, 0.25, 0.46);
    g.add(body, slot, louver, led);
    const N = 36, puffs = [];
    const mat = new T.MeshBasicMaterial({ color: TINT.cool, transparent: true, opacity: 0.6 });
    for (let i = 0; i < N; i++) {
      const p = new T.Mesh(new T.SphereGeometry(0.045, 8, 6), mat);
      p.userData = { x: (Math.random() - 0.5) * 2.6, ph: Math.random(), sp: 0.5 + Math.random() * 0.6 };
      puffs.push(p); g.add(p);
    }
    g.position.y = 0.7;
    g.rotation.x = 0.18;
    scene.add(g);
    let flow = 0, tilt = 0, color = new T.Color(TINT.off);
    return {
      tick(t, st, dt) {
        const m = MODES.includes(st.mode) ? st.mode : "off";
        flow += ((m === "off" ? 0 : m === "fan" ? 0.7 : 1) - flow) * Math.min(1, dt * 2);
        tilt += (((m === "heat" ? 0.9 : 0.35) + Math.sin(t * 0.8) * 0.12 * flow) - tilt) * Math.min(1, dt * 3);
        louver.rotation.x = tilt;
        color.lerp(new T.Color(TINT[m]), Math.min(1, dt * 4));
        led.material.color.copy(color); mat.color.copy(color);
        mat.opacity = 0.65 * flow;
        puffs.forEach((p) => {
          const u = p.userData, k = (t * u.sp * 0.5 + u.ph) % 1;
          p.position.set(u.x * (0.6 + k), -0.55 - k * 2.2, 0.55 + k * 0.9);
          p.scale.setScalar(0.5 + k * 1.4);
          p.visible = flow > 0.05;
        });
        g.rotation.y = Math.sin(t * 0.35) * 0.16 - 0.08;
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

  NuxivaDesk.register("ac_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const mode = MODES.includes(data.mode) ? data.mode : "off";
      const temp = ctx.num(data.temp), target = ctx.num(data.target);
      const name = ctx.str(data.name, 40) || ctx.t("ac");
      const r = frame(el, ctx, "ac", FLAT, `${ctx.head({ icon: "home", label: ctx.t("label"), title: name })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { mode };
      if (r.view) r.view.update(r.last);
      const parts = [ctx.t(`mode_${mode}`)];
      if (temp !== null) parts.push(`${Math.round(temp * 10) / 10}°`);
      if (target !== null && mode !== "off") parts.push(`→ ${Math.round(target * 10) / 10}°`);
      r.line.textContent = parts.join(" · ");
      el.dataset.x3d = mode;
    },
  });
})();
