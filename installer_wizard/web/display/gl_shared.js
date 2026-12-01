(() => {
  const MAX_PIXELS = 3840 * 2160, PER_FRAME = 4;
  const views = new Set();
  let renderer = null, raf = 0, size = { w: 0, h: 0 }, turn = 0;

  function engine() {
    if (renderer) return renderer;
    renderer = new THREE.WebGLRenderer({ canvas: document.createElement("canvas"), antialias: true, alpha: true });
    renderer.setPixelRatio(1);
    renderer.setClearColor(0x000000, 0);
    renderer.autoClear = false;
    return renderer;
  }

  function ratioFor(w, h) {
    const want = Math.min(2, window.devicePixelRatio || 1);
    return Math.min(want, Math.sqrt(MAX_PIXELS / Math.max(1, w * h)));
  }

  function resize(r, w, h) {
    size = { w, h };
    r.setSize(w, h, false);
  }

  function draw(r, v, now) {
    const w = v.canvas.clientWidth, h = v.canvas.clientHeight;
    if (!w || !h) return null;
    const ratio = ratioFor(w, h), pw = Math.max(1, Math.floor(w * ratio)), ph = Math.max(1, Math.floor(h * ratio));
    if (v.canvas.width !== pw || v.canvas.height !== ph) {
      v.canvas.width = pw; v.canvas.height = ph;
      v.camera.aspect = w / h; v.camera.updateProjectionMatrix();
    }
    if (pw > size.w || ph > size.h) resize(r, Math.max(size.w, pw), Math.max(size.h, ph));
    if (v.tick) v.tick(now);
    r.outputEncoding = v.encoding;
    r.setViewport(0, 0, pw, ph);
    r.setScissor(0, 0, pw, ph);
    r.setScissorTest(true);
    r.clear();
    r.render(v.scene, v.camera);
    v.ctx.clearRect(0, 0, pw, ph);
    v.ctx.drawImage(r.domElement, 0, r.domElement.height - ph, pw, ph, 0, 0, pw, ph);
    if (v.after) v.after();
    return { w: pw, h: ph };
  }

  function frame(now) {
    raf = views.size ? requestAnimationFrame(frame) : 0;
    if (document.hidden || !views.size) return;
    const r = engine(), need = { w: 0, h: 0 };
    const live = [];
    for (const v of [...views]) {
      if (!v.canvas.isConnected) { views.delete(v); if (v.gone) v.gone(); continue; }
      if (!v.resting()) live.push(v);
    }
    const count = Math.min(PER_FRAME, live.length), start = live.length ? turn % live.length : 0;
    turn = live.length ? (start + count) % live.length : 0;
    for (let k = 0; k < count; k++) {
      const used = draw(r, live[(start + k) % live.length], now);
      if (used) { need.w = Math.max(need.w, used.w); need.h = Math.max(need.h, used.h); }
    }
    if (need.w && (size.w > need.w * 2 || size.h > need.h * 2)) resize(r, need.w, need.h);
  }

  function attach({ canvas, scene, camera, resting, tick, after, gone, encoding }) {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("canvas");
    const v = { canvas, ctx, scene, camera, tick, after, gone, resting: resting || (() => false), encoding: encoding ?? THREE.LinearEncoding };
    views.add(v);
    if (!raf) raf = requestAnimationFrame(frame);
    return Object.freeze({ renderer: engine(), detach: () => views.delete(v) });
  }

  window.NuxivaGL = Object.freeze({ attach, get views() { return views.size; }, get size() { return { ...size }; } });
})();
