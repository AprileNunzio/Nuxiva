(() => {
  function build(T, scene) {
    const g = new T.Group();
    const paper = new T.MeshStandardMaterial({ color: 0xfaf6ea, emissive: 0x3a3426, roughness: 0.8 });
    const shade = new T.MeshStandardMaterial({ color: 0xe9dfc8, emissive: 0x2c2618, roughness: 0.8, side: T.DoubleSide });
    const back = new T.Mesh(new T.BoxGeometry(2.4, 1.5, 0.08), paper);
    const letter = new T.Mesh(new T.BoxGeometry(2.0, 1.2, 0.02), new T.MeshStandardMaterial({ color: 0xffffff, roughness: 0.9 }));
    letter.position.set(0, 0, 0.06);
    const front = new T.Mesh(new T.BoxGeometry(2.4, 0.9, 0.05), shade);
    front.position.set(0, -0.3, 0.11);
    const flapGeo = new T.BufferGeometry();
    flapGeo.setAttribute("position", new T.BufferAttribute(new Float32Array([-1.2, 0, 0, 1.2, 0, 0, 0, -0.95, 0]), 3));
    flapGeo.computeVertexNormals();
    const flap = new T.Group();
    flap.position.set(0, 0.75, 0.12);
    const flapMesh = new T.Mesh(flapGeo, shade);
    flap.add(flapMesh);
    const seal = new T.Mesh(new T.CircleGeometry(0.13, 20), new T.MeshBasicMaterial({ color: 0xe11d48 }));
    seal.position.set(0, -0.78, 0.01);
    flap.add(seal);
    const extras = [];
    for (let i = 1; i <= 2; i++) {
      const e = new T.Mesh(new T.BoxGeometry(2.4, 1.5, 0.08), paper);
      e.position.set(0.12 * i, -0.08 * i, -0.1 * i);
      e.rotation.z = -0.05 * i;
      g.add(e);
      extras.push(e);
    }
    g.add(back, letter, front, flap);
    scene.add(g);
    let open = 0, enter = 0, last = -1;
    return {
      tick(t, st, dt) {
        const want = st.state === "open" ? 1 : 0;
        if (st.count !== last) { enter = 0; last = st.count; }
        enter = Math.min(1, enter + dt * 1.6);
        const bounce = 1 - Math.pow(1 - enter, 3) + Math.sin(enter * Math.PI) * 0.08;
        open += (want - open) * Math.min(1, dt * 5);
        flap.rotation.x = -open * Math.PI * 0.92;
        letter.position.y = open * 0.55;
        letter.position.z = 0.06 + open * 0.06;
        extras.forEach((e, i) => { e.visible = (st.count || 1) > i + 1; });
        g.position.x = (1 - bounce) * -4;
        g.position.y = Math.sin(t * 1.4) * 0.05 + (open ? 0.1 : 0);
        g.rotation.y = Math.sin(t * 0.5) * 0.2 - 0.1;
        g.rotation.z = (1 - bounce) * 0.4;
      },
    };
  }

  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="6" y="14" width="52" height="36" rx="5"/><path d="M8 18l24 18 24-18"/></svg>';

  const refs = new WeakMap();

  NuxivaDesk.register("mail_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const count = Math.max(0, Math.min(999, Math.round(ctx.num(data.count) ?? 0)));
      const state = data.state === "open" ? "open" : "closed";
      const from = ctx.str(data.from, 60), subject = ctx.str(data.subject, 100);
      let r = refs.get(el);
      if (!r || !el.contains(r.stage)) {
        el.innerHTML = `${ctx.head({ icon: "mail", label: ctx.t("label"), title: ctx.t("title") })}<div class="m3d-stage"><span class="m3d-badge" aria-hidden="true"></span></div><div class="m3d-line" role="status"></div>`;
        r = { stage: el.querySelector(".m3d-stage"), badge: el.querySelector(".m3d-badge"), line: el.querySelector(".m3d-line"), view: null };
        refs.set(el, r);
        window.NuxivaWidget3D.mount(r.stage, build).then((view) => {
          if (!view) { r.stage.classList.add("flat"); r.stage.insertAdjacentHTML("afterbegin", FLAT); return; }
          r.view = view;
          view.update(r.last);
        });
      }
      r.last = { count, state };
      if (r.view) r.view.update(r.last);
      r.badge.textContent = count > 99 ? "99+" : String(count);
      r.badge.hidden = count < 1;
      r.line.textContent = state === "open" && (from || subject)
        ? [from, subject].filter(Boolean).join(" · ")
        : count ? ctx.count("unread", count) : ctx.t("none");
      el.dataset.m3d = state;
    },
  });
})();
