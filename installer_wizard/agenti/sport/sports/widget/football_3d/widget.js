(() => {
  const STATES = ["next", "live", "goal", "final"];
  const FLAT = '<svg viewBox="0 0 64 64" width="96" height="96" aria-hidden="true" fill="none" stroke="currentColor" stroke-width="3"><circle cx="32" cy="32" r="22"/><path d="M32 20l10 7-4 12H26l-4-12z"/></svg>';

  function build(T, scene) {
    const g = new T.Group();
    const pitch = new T.Mesh(new T.PlaneGeometry(7, 4), new T.MeshStandardMaterial({ color: 0x15803d, roughness: 0.95 }));
    pitch.rotation.x = -Math.PI / 2; pitch.position.y = -0.75;
    const post = new T.MeshStandardMaterial({ color: 0xf8fafc, metalness: 0.3, roughness: 0.4 });
    const bar = (x, y, w, h) => { const m = new T.Mesh(new T.BoxGeometry(w, h, 0.07), post); m.position.set(x, y, -1.1); return m; };
    const net = new T.Mesh(new T.PlaneGeometry(2.3, 1.2, 12, 6), new T.MeshBasicMaterial({ color: 0xe2e8f0, wireframe: true, transparent: true, opacity: 0.5 }));
    net.position.set(0, -0.15, -1.25);
    const ballMat = new T.MeshStandardMaterial({ color: 0xffffff, roughness: 0.45, flatShading: true });
    const ball = new T.Mesh(new T.IcosahedronGeometry(0.28, 1), ballMat);
    const dark = new T.MeshStandardMaterial({ color: 0x111827, roughness: 0.6, flatShading: true });
    const dirs = [[1, 1, 1], [-1, 1, 1], [1, -1, 1], [-1, -1, 1], [1, 1, -1], [-1, 1, -1], [1, -1, -1], [-1, -1, -1], [0, 1.6, 0], [0, -1.6, 0]];
    dirs.forEach((v) => { const s = new T.Mesh(new T.IcosahedronGeometry(0.075, 0), dark); const n = new T.Vector3(...v).normalize().multiplyScalar(0.285); s.position.copy(n); ball.add(s); });
    const flash = new T.Mesh(new T.SphereGeometry(0.9, 18, 12), new T.MeshBasicMaterial({ color: 0xfde047, transparent: true, opacity: 0 }));
    g.add(pitch, bar(-1.2, -0.15, 0.07, 1.2), bar(1.2, -0.15, 0.07, 1.2), bar(0, 0.45, 2.45, 0.07), net, ball, flash);
    g.rotation.x = 0.28;
    scene.add(g);
    let phase = 0, prev = "next", glow = 0;
    return {
      tick(t, st, dt) {
        const s = STATES.includes(st.state) ? st.state : "next";
        if (s !== prev) { phase = 0; prev = s; }
        phase += dt;
        if (s === "live") {
          ball.position.set(Math.sin(t * 1.1) * 1.6, -0.47 + Math.abs(Math.sin(t * 3)) * 0.35, Math.cos(t * 1.1) * 0.6 + 0.2);
          ball.rotation.set(t * 2.4, t * 1.7, 0);
        } else if (s === "goal") {
          const k = Math.min(1, phase / 0.9);
          ball.position.set(0.3 * (1 - k), -0.2 + Math.sin(k * Math.PI) * 0.4, 1.2 - 2.3 * k);
          ball.rotation.x -= dt * 14;
          glow = k >= 1 ? Math.max(0, glow - dt * 1.2) : 1;
          net.position.z = -1.25 - (k >= 1 ? Math.max(0, 0.25 - (phase - 0.9) * 0.4) : 0);
        } else {
          ball.position.set(0, -0.47, 0.5);
          ball.rotation.y += dt * (s === "final" ? 0 : 0.6);
          glow = 0;
        }
        flash.position.copy(ball.position);
        flash.material.opacity = s === "goal" ? glow * 0.4 : 0;
        g.rotation.y = Math.sin(t * 0.3) * 0.15;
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

  NuxivaDesk.register("football_3d", {
    render(el, d, ctx) {
      const data = d && typeof d === "object" ? d : {};
      const state = STATES.includes(data.state) ? data.state : "next";
      const side = (t) => { const o = t && typeof t === "object" ? t : {}; const s = ctx.num(o.score); return { name: ctx.pick(o, ["short", "name", "abbr"], 30), score: s === null ? 0 : Math.max(0, Math.floor(s)) }; };
      const h = side(data.home), a = side(data.away);
      const r = frame(el, ctx, "football", FLAT, `${ctx.head({ icon: "star", label: ctx.t("label"), title: ctx.t("match") })}<div class="x3d-stage"></div><div class="x3d-line" role="status"></div>`);
      r.last = { state };
      if (r.view) r.view.update(r.last);
      r.line.textContent = `${h.name} ${h.score} – ${a.score} ${a.name} · ${ctx.t(`state_${state}`)}`.trim();
      el.dataset.x3d = state;
    },
  });
})();
