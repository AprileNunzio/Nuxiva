(() => {
  // Shared 3D stage for widgets. Models are built from code (no downloads, nothing to license), the scene is created only when
  // the widget is visible, drawn at a capped frame rate and dropped on weak devices, where the widget keeps its flat look.
  const VER = window.NUXIVA_ASSET_V ? `?v=${window.NUXIVA_ASSET_V}` : "";
  let loading = null;

  const capable = () => {
    if (window.matchMedia && matchMedia("(prefers-reduced-motion: reduce)").matches) return false;
    const gov = window.nuxivaGovernor;
    if (gov && gov.policy && gov.policy.enabled === false) return false;
    if ((navigator.hardwareConcurrency || 4) <= 2 || (navigator.deviceMemory || 4) < 2) return false;
    try { const c = document.createElement("canvas"); return !!(c.getContext("webgl2") || c.getContext("webgl")); } catch { return false; }
  };

  const three = () => loading || (loading = window.THREE ? Promise.resolve(window.THREE) : new Promise((ok, ko) => {
    const s = document.createElement("script");
    s.src = `/vendor/three.min.js${VER}`; s.onload = () => ok(window.THREE); s.onerror = () => { loading = null; ko(new Error("three")); };
    document.head.appendChild(s);
  }));

  // build(THREE, scene) returns { tick(t, state, dt), dispose() }. The result tells the caller whether 3D is on.
  async function mount(host, build, { fps = 30, camera = [0, 0.4, 4.2] } = {}) {
    if (!capable()) return null;
    let T;
    try { T = await three(); } catch { return null; }
    const canvas = document.createElement("canvas");
    canvas.className = "w3d";
    host.appendChild(canvas);
    const renderer = new T.WebGLRenderer({ canvas, antialias: true, alpha: true, powerPreference: "low-power" });
    renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 1.75));
    const scene = new T.Scene(), cam = new T.PerspectiveCamera(32, 1, 0.1, 50);
    cam.position.set(...camera);
    scene.add(new T.HemisphereLight(0xdfeaff, 0x1a2233, 1.1));
    const key = new T.DirectionalLight(0xffffff, 1.6);
    key.position.set(2.5, 3, 4);
    scene.add(key);
    const model = build(T, scene);
    let state = {}, visible = true, last = 0, raf = 0, stopped = false;
    const size = () => {
      const w = host.clientWidth || 200, h = host.clientHeight || 160;
      renderer.setSize(w, h, false); cam.aspect = w / h; cam.updateProjectionMatrix();
    };
    const frame = (now) => {
      raf = 0;
      if (stopped || !visible || document.hidden) return;
      if (now - last >= 1000 / fps) { model.tick(now / 1000, state, Math.min(0.1, (now - last) / 1000)); renderer.render(scene, cam); last = now; }
      raf = requestAnimationFrame(frame);
    };
    const wake = () => { if (!raf && !stopped) raf = requestAnimationFrame(frame); };
    const io = new IntersectionObserver((e) => { visible = e[0].isIntersecting; wake(); });
    io.observe(host);
    const ro = new ResizeObserver(size);
    ro.observe(host);
    document.addEventListener("visibilitychange", wake);
    size(); wake();
    return {
      update(next) { state = next || {}; wake(); },
      dispose() {
        stopped = true; cancelAnimationFrame(raf); io.disconnect(); ro.disconnect();
        document.removeEventListener("visibilitychange", wake);
        scene.traverse((o) => { if (o.geometry) o.geometry.dispose(); if (o.material) [].concat(o.material).forEach((m) => m.dispose()); });
        renderer.dispose(); canvas.remove();
      },
    };
  }

  const ease = (a, b, k) => a + (b - a) * k;
  window.NuxivaWidget3D = Object.freeze({ mount, capable, ease });
})();
