(() => {
  const STATES = ["idle", "running", "spin", "blocked", "done"];
  const COLORS = { idle: 0x64748b, running: 0x38bdf8, spin: 0xa78bfa, blocked: 0xef4444, done: 0x34d399 };

  function build(T, scene) {
    const g = new T.Group();
    const white = new T.MeshStandardMaterial({ color: 0xe8edf5, roughness: 0.35, metalness: 0.1 });
    const body = new T.Mesh(new T.BoxGeometry(2, 2.4, 1.8), white);
    const top = new T.Mesh(new T.BoxGeometry(2.04, 0.12, 1.84), new T.MeshStandardMaterial({ color: 0xcfd8e6, roughness: 0.3 }));
    top.position.y = 1.26;
    const panel = new T.Mesh(new T.BoxGeometry(2, 0.42, 0.06), new T.MeshStandardMaterial({ color: 0x1f2937, roughness: 0.5 }));
    panel.position.set(0, 0.98, 0.92);
    const led = new T.Mesh(new T.CircleGeometry(0.09, 20), new T.MeshBasicMaterial({ color: COLORS.idle }));
    led.position.set(0.7, 0.98, 0.955);
    const ring = new T.Mesh(new T.TorusGeometry(0.68, 0.09, 14, 40), new T.MeshStandardMaterial({ color: 0x9aa7b8, metalness: 0.7, roughness: 0.3 }));
    ring.position.set(0, -0.2, 0.92);
    const glass = new T.Mesh(new T.CircleGeometry(0.64, 36), new T.MeshPhysicalMaterial({ color: 0x9cc9ff, transparent: true, opacity: 0.28, roughness: 0.05 }));
    glass.position.set(0, -0.2, 0.93);
    const water = new T.Mesh(new T.CircleGeometry(0.6, 36), new T.MeshBasicMaterial({ color: 0x38bdf8, transparent: true, opacity: 0.5 }));
    water.position.set(0, -0.2, 0.9);
    const drum = new T.Group();
    drum.position.set(0, -0.2, 0.88);
    const spoke = new T.MeshStandardMaterial({ color: 0x7c8aa0, metalness: 0.6, roughness: 0.4 });
    for (let i = 0; i < 3; i++) {
      const bar = new T.Mesh(new T.BoxGeometry(1.1, 0.12, 0.05), spoke);
      bar.rotation.z = (i * Math.PI) / 3;
      drum.add(bar);
    }
    const cloth = new T.Mesh(new T.SphereGeometry(0.2, 12, 10), new T.MeshStandardMaterial({ color: 0xf59e0b, roughness: 0.9 }));
    cloth.position.set(0.25, -0.15, 0.04);
    drum.add(cloth);
    const lock = new T.Mesh(new T.TorusGeometry(0.08, 0.025, 8, 16), new T.MeshBasicMaterial({ color: 0xef4444 }));
    lock.position.set(0, 0.2, 1.0);
    g.add(body, top, panel, led, ring, drum, water, glass, lock);
    g.rotation.x = 0.08;
    scene.add(g);
    let spin = 0, shake = 0, wet = 0, glow = new T.Color(COLORS.idle);
    return {
      tick(t, st, dt) {
        const s = STATES.includes(st.state) ? st.state : "idle";
        const target = { idle: 0, running: 2.2, spin: 16, blocked: 0, done: 0 }[s];
        spin += (target - spin) * Math.min(1, dt * 3);
        drum.rotation.z += spin * dt;
        shake = s === "spin" ? 0.012 : s === "blocked" ? 0.02 * Math.max(0, Math.sin(t * 9)) : 0;
        g.position.x = Math.sin(t * 60) * shake;
        wet += ((s === "running" ? 0.9 : s === "spin" ? 0.15 : 0) - wet) * Math.min(1, dt * 2);
        water.scale.set(1, Math.max(0.001, wet), 1);
        water.position.y = -0.2 - 0.6 * (1 - wet) + (Math.sin(t * 3) * 0.02) * wet;
        glow.lerp(new T.Color(COLORS[s]), Math.min(1, dt * 4));
        led.material.color.copy(glow);
        led.scale.setScalar(s === "idle" ? 1 : 0.9 + 0.2 * Math.abs(Math.sin(t * (s === "blocked" ? 6 : 2.5))));
        lock.visible = s === "blocked";
        g.rotation.y = Math.sin(t * 0.4) * 0.22 - 0.12;
        g.position.y = s === "done" ? Math.abs(Math.sin(t * 2)) * 0.05 : 0;
      },
    };
  }

  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><rect x="10" y="6" width="44" height="52" rx="6"/><circle cx="32" cy="36" r="13"/><circle cx="19" cy="14" r="2"/></svg>';

  const refs = new WeakMap();

  NuxivaDesk.register("appliance_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const state = STATES.includes(data.state) ? data.state : "idle";
      const left = ctx.num(data.remaining_min);
      const name = ctx.str(data.name, 40) || ctx.t("washer");
      let r = refs.get(el);
      if (!r || !el.contains(r.stage)) {
        el.innerHTML = `${ctx.head({ icon: "home", label: ctx.t("label"), title: name })}<div class="a3d-stage"></div><div class="a3d-state" role="status"></div>`;
        r = { stage: el.querySelector(".a3d-stage"), line: el.querySelector(".a3d-state"), view: null };
        refs.set(el, r);
        window.NuxivaWidget3D.mount(r.stage, build).then((view) => {
          if (!view) { r.stage.classList.add("flat"); r.stage.innerHTML = FLAT; return; }
          r.view = view;
          view.update(r.last);
        });
      }
      r.last = { state };
      if (r.view) r.view.update(r.last);
      r.stage.dataset.state = state;
      r.line.textContent = ctx.t(`state_${state}`) + (left !== null && (state === "running" || state === "spin") ? ` · ${ctx.count("minutes_left", Math.max(1, Math.round(left)))}` : "");
      el.dataset.a3d = state;
    },
  });
})();
