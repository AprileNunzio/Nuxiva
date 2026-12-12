(() => {
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="16" y="8" width="32" height="48" rx="6"/><circle cx="32" cy="38" r="10"/><circle cx="32" cy="20" r="4"/></svg>';
  

  function build(T, scene) {
    const g = new T.Group();
    const box = new T.Mesh(new T.BoxGeometry(1.5, 2.2, 1), new T.MeshStandardMaterial({ color: 0x1e293b, roughness: 0.6, metalness: 0.2 }));
    const coneMat = new T.MeshStandardMaterial({ color: 0x475569, roughness: 0.5, emissive: 0x4c1d95, emissiveIntensity: 0.4 });
    const woofer = new T.Mesh(new T.CylinderGeometry(0.5, 0.42, 0.18, 28), coneMat);
    woofer.rotation.x = Math.PI / 2; woofer.position.set(0, -0.35, 0.55);
    const tweeter = new T.Mesh(new T.CylinderGeometry(0.22, 0.18, 0.12, 20), coneMat);
    tweeter.rotation.x = Math.PI / 2; tweeter.position.set(0, 0.65, 0.53);
    const ring = new T.Mesh(new T.TorusGeometry(0.55, 0.04, 8, 28), new T.MeshStandardMaterial({ color: 0xa78bfa, emissive: 0xa78bfa, emissiveIntensity: 0.8 }));
    ring.position.set(0, -0.35, 0.6);
    const halo = window.NuxivaWidget3D.glow(T, 0xa78bfa, 4.5);
    halo.position.set(0, -0.2, 0.4);
    g.add(box, woofer, tweeter, ring, halo);
    g.scale.setScalar(0.85);
    scene.add(g);
    let amp = 0;
    return {
      tick(t, st, dt) {
        const beat = st.playing ? Math.pow(Math.abs(Math.sin(t * 5.2)), 3) : 0;
        amp += (beat - amp) * Math.min(1, dt * 12);
        woofer.scale.set(1 + amp * 0.12, 1, 1 + amp * 0.12);
        woofer.position.z = 0.55 + amp * 0.07;
        tweeter.scale.setScalar(1 + amp * 0.08);
        ring.scale.setScalar(1 + amp * 0.18);
        halo.material.opacity = st.playing ? 0.12 + amp * 0.3 : 0.04;
        g.rotation.y = Math.sin(t * 0.7) * 0.45;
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

  NuxivaDesk.register("music_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const title = ctx.str(data.title, 80), artist = ctx.str(data.artist, 60);
      const playing = !!title;
      const r = frame(el, ctx, FLAT, `${ctx.head({ icon: "music", label: ctx.t("label"), title: artist })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { playing };
      if (r.view) r.view.update(r.last);
      r.line.textContent = playing ? title : ctx.t("idle");
      el.dataset.x3d = playing ? "on" : "off";
    },
  });
})();
