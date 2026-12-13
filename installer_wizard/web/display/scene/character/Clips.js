(function (J) {
  "use strict";
  const { THREE } = J;
  const C = (J.Char = J.Char || {});
  const BASE = "/api/avatars/movements/files/animazioni_60fps/";
  const KEEP = 8, SPEED = [0.25, 3];
  const loaded = new Map();
  let index = null, warming = null;

  // The shared movement library: one set of clips, adapted to whichever character is on screen by the existing retargeting.
  function warm() {
    warming = warming || fetch(BASE + "indice.json", { cache: "no-cache" })
      .then((r) => (r.ok ? r.json() : null))
      .then((data) => { index = data && data.aliases ? data : null; return index; })
      .catch(() => { warming = null; return null; });
    return warming;
  }

  const key = (name) => String(name || "").trim().toLowerCase().replace(/\s+/g, "_");
  const known = (name) => !!(index && index.aliases[key(name)]);

  function pick(name, tags) {
    const ids = (index && index.aliases[key(name)]) || [];
    const list = ids.map((id) => index.actions[id]).filter((a) => a && (tags || []).every((t) => (a.tags || []).includes(t)));
    list.sort((a, b) => Number(a.classification_needs_review) - Number(b.classification_needs_review) || a.id.localeCompare(b.id));
    return list[0] || null;
  }

  async function fbx(url) {
    if (!THREE.FBXLoader && J.loadScript) {
      for (const s of ["/vendor/fflate.min.js", "/vendor/NURBSUtils.js", "/vendor/NURBSCurve.js", "/vendor/FBXLoader.js"]) await J.loadScript(s);
    }
    if (!THREE.FBXLoader) throw new Error("FBXLoader non disponibile");
    return new Promise((ok, ko) => new THREE.FBXLoader().load(url, ok, undefined, () => ko(new Error("clip non caricata"))));
  }

  // Library clips carry root motion: keep the hips over the same spot so the character never walks off the stage.
  function inPlace(clip) {
    for (const track of clip.tracks) {
      if (!track.name.endsWith(".position")) continue;
      const v = track.values;
      for (let i = 3; i < v.length; i += 3) { v[i] = v[0]; v[i + 2] = v[2]; }
    }
  }

  async function play(avatar, name, opts = {}) {
    if (!avatar || !avatar.motion || !avatar.root) return false;
    await warm();
    const entry = pick(name, opts.tags);
    if (!entry) return false;
    const id = "clip:" + entry.id, motion = avatar.motion;
    if (!motion.entries[id]) {
      try {
        if (!loaded.has(entry.id)) loaded.set(entry.id, fbx(BASE + entry.file));
        const group = await loaded.get(entry.id);
        const clip = group.animations.find((c) => c.tracks.length && c.duration > 0);
        const fitted = clip && C.retarget(clip, group, avatar.root);
        if (!fitted) return false;
        inPlace(fitted);
        const action = motion.mixer.clipAction(fitted);
        action.setLoop(THREE.LoopOnce, 1);
        action.clampWhenFinished = true;
        action.setEffectiveWeight(0);
        const speed = Math.min(SPEED[1], Math.max(SPEED[0], Number(opts.speed) || entry.suggested_playback_speed || 1));
        action.setEffectiveTimeScale(speed);
        motion.entries[id] = { action, w: 0, until: 0, once: true, dur: fitted.duration / speed };
        const old = Object.keys(motion.entries).filter((k) => k.startsWith("clip:"));
        while (old.length > KEEP) { const k = old.shift(); motion.entries[k].action.stop(); delete motion.entries[k]; }
      } catch (err) {
        console.warn("Movimento non disponibile", name, err);
        loaded.delete(entry.id);
        return false;
      }
    }
    return motion.once(id);
  }

  C.Clips = { warm, known, play };
  setTimeout(() => { if (!document.hidden) warm(); }, 4000);
})(window.Nuxiva3D);
