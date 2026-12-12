(() => {
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><path d="M20 44a10 10 0 010-20 14 14 0 0126 4 8 8 0 010 16z"/></svg>';
  const KINDS = { clear: "sun", night: "moon", night_partly: "moon", partly: "cloud", cloudy: "cloud", fog: "cloud", drizzle: "rain", rain: "rain", snow: "snow", thunder: "storm", storm: "storm" };

  function build(T, scene) {
    const g = new T.Group();
    const white = new T.MeshStandardMaterial({ color: 0xf1f5f9, roughness: 0.9 });
    const dark = new T.MeshStandardMaterial({ color: 0x64748b, roughness: 0.9 });
    const sunMat = new T.MeshStandardMaterial({ color: 0xfde047, emissive: 0xfbbf24, emissiveIntensity: 1.2 });
    const sun = new T.Mesh(new T.SphereGeometry(0.6, 24, 18), sunMat);
    const sunGlow = window.NuxivaWidget3D.glow(T, 0xfde047, 4);
    sun.add(sunGlow);
    const moon = new T.Mesh(new T.SphereGeometry(0.5, 24, 18), new T.MeshStandardMaterial({ color: 0xe2e8f0, emissive: 0x94a3b8, emissiveIntensity: 0.6 }));
    const cloud = new T.Group();
    const puff = (x, y, r) => { const m = new T.Mesh(new T.SphereGeometry(r, 18, 14), white); m.position.set(x, y, 0); cloud.add(m); return m; };
    puff(-0.6, -0.05, 0.45); puff(0, 0.2, 0.62); puff(0.65, -0.05, 0.48); puff(0.1, -0.15, 0.5);
    const N = 70, geo = new T.BufferGeometry(), pos = new Float32Array(N * 3);
    for (let i = 0; i < N; i++) { pos[i * 3] = (Math.random() - 0.5) * 2; pos[i * 3 + 1] = -Math.random() * 1.8; pos[i * 3 + 2] = (Math.random() - 0.5) * 0.8; }
    geo.setAttribute("position", new T.BufferAttribute(pos, 3));
    const drops = new T.Points(geo, new T.PointsMaterial({ color: 0x7dd3fc, size: 0.07, transparent: true, opacity: 0.9 }));
    drops.position.y = -0.35;
    const flash = window.NuxivaWidget3D.glow(T, 0xfef08a, 5);
    flash.position.set(0, 0.2, 0.8);
    sun.position.set(0.55, 0.55, -0.3); moon.position.copy(sun.position);
    cloud.position.y = 0.25;
    g.add(sun, moon, cloud, drops, flash);
    g.position.y = 0.2;
    scene.add(g);
    return {
      tick(t, st, dt) {
        const k = st.kind || "cloud";
        const clear = k === "sun" || k === "moon";
        sun.visible = k === "sun" || k === "cloud"; moon.visible = k === "moon";
        cloud.visible = !clear; cloud.children.forEach((m) => { m.material = k === "storm" ? dark : white; });
        sun.scale.setScalar(k === "cloud" ? 0.7 : 1 + Math.sin(t * 2) * 0.04);
        sunGlow.material.opacity = k === "sun" ? 0.35 : 0.12;
        const fall = k === "rain" || k === "storm" || k === "snow";
        drops.visible = fall;
        drops.material.color.set(k === "snow" ? 0xffffff : 0x7dd3fc);
        if (fall) {
          const p = geo.attributes.position, sp = k === "snow" ? 0.5 : 2.6;
          for (let i = 0; i < N; i++) {
            let y = p.getY(i) - dt * sp; if (y < -1.8) y = 0;
            p.setY(i, y); if (k === "snow") p.setX(i, p.getX(i) + Math.sin(t + i) * dt * 0.2);
          }
          p.needsUpdate = true;
        }
        flash.material.opacity = k === "storm" && Math.sin(t * 7) > 0.92 ? 0.8 : 0;
        cloud.position.x = Math.sin(t * 0.4) * 0.15;
        g.rotation.y = Math.sin(t * 0.3) * 0.2;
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

  NuxivaDesk.register("weather_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const k = KINDS[ctx.str(data.icon, 24)] || "cloud";
      const temp = ctx.num(data.temp ?? data.temperature);
      const place = ctx.str(data.place, 40);
      const r = frame(el, ctx, FLAT, `${ctx.head({ icon: "weather", label: ctx.t("label"), title: place })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { kind: k };
      if (r.view) r.view.update(r.last);
      r.line.textContent = `${ctx.t(k)}${temp === null || temp === undefined ? "" : ` · ${Math.round(temp)}°`}`;
      el.dataset.x3d = "on";
    },
  });
})();
