(() => {
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="14" y="28" width="36" height="26" rx="4"/><path d="M22 28v-6a10 10 0 0120 0v6"/></svg>';
  

  function build(T, scene) {
    const g = new T.Group();
    const bodyMat = new T.MeshStandardMaterial({ color: 0x34d399, metalness: 0.5, roughness: 0.35, emissive: 0x064e3b, emissiveIntensity: 0.5 });
    const body = new T.Mesh(new T.BoxGeometry(1.5, 1.1, 0.6), bodyMat);
    body.position.y = -0.3;
    const metal = new T.MeshStandardMaterial({ color: 0xcbd5e1, metalness: 0.9, roughness: 0.25 });
    const shackle = new T.Group();
    const arc = new T.Mesh(new T.TorusGeometry(0.45, 0.1, 12, 24, Math.PI), metal);
    const l1 = new T.Mesh(new T.CylinderGeometry(0.1, 0.1, 0.4, 12), metal); l1.position.set(-0.45, -0.2, 0);
    const l2 = l1.clone(); l2.position.x = 0.45;
    shackle.add(arc, l1, l2);
    shackle.position.set(0, 0.35, 0);
    const hole = new T.Mesh(new T.CylinderGeometry(0.1, 0.1, 0.62, 12), new T.MeshStandardMaterial({ color: 0x0f172a }));
    hole.rotation.x = Math.PI / 2; hole.position.set(0, -0.2, 0);
    const halo = window.NuxivaWidget3D.glow(T, 0x34d399, 4);
    halo.position.y = -0.2;
    g.add(body, shackle, hole, halo);
    scene.add(g);
    let open = 0;
    return {
      tick(t, st, dt) {
        open += ((st.locked === false ? 1 : 0) - open) * Math.min(1, dt * 5);
        shackle.position.y = 0.35 + open * 0.22;
        shackle.rotation.y = open * Math.PI * 0.9;
        const c = st.locked === false ? 0xfbbf24 : 0x34d399;
        bodyMat.color.setHex(c); bodyMat.emissive.setHex(st.locked === false ? 0x78350f : 0x064e3b);
        halo.material.color.setHex(c); halo.material.opacity = 0.18 + Math.sin(t * 2) * 0.04;
        g.rotation.y = Math.sin(t * 0.6) * 0.35;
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

  NuxivaDesk.register("door_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const locked = data.locked !== false;
      const name = ctx.str(data.name, 40) || ctx.t("door");
      const r = frame(el, ctx, FLAT, `${ctx.head({ icon: "lock", label: ctx.t("label"), title: name })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { locked };
      if (r.view) r.view.update(r.last);
      r.line.textContent = locked ? ctx.t("locked") : ctx.t("unlocked");
      el.dataset.x3d = locked ? "on" : "off";
    },
  });
})();
