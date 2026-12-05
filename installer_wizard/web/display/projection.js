(() => {
  const KEY = "nuxiva.display.projection";
  const MODES = Object.freeze(["off", "black", "transparent"]);
  const read = () => {
    const fromUrl = new URLSearchParams(location.search).get("projection");
    if (MODES.includes(fromUrl)) {
      try { localStorage.setItem(KEY, fromUrl); } catch (err) {}
      return fromUrl;
    }
    try { const v = localStorage.getItem(KEY); return MODES.includes(v) ? v : "off"; } catch (err) { return "off"; }
  };
  const apply = (mode) => {
    const on = mode === "black" || mode === "transparent";
    for (const el of [document.documentElement, document.body]) {
      if (!el) continue;
      if (on) el.dataset.projection = mode; else delete el.dataset.projection;
    }
    window.dispatchEvent(new CustomEvent("nuxiva-projection", { detail: { mode } }));
  };
  const set = (mode) => {
    const next = MODES.includes(mode) ? mode : "off";
    try { localStorage.setItem(KEY, next); } catch (err) {}
    apply(next);
    return next;
  };
  const bind = () => {
    const select = document.getElementById("projection-pref");
    if (!select) return;
    select.value = read();
    select.addEventListener("change", (e) => { set(e.target.value); e.target.value = read(); });
  };
  apply(read());
  if (document.readyState === "loading") document.addEventListener("DOMContentLoaded", bind); else bind();
  window.addEventListener("storage", (e) => { if (e.key === KEY) apply(read()); });
  window.NuxivaProjection = Object.freeze({ get: read, set, modes: MODES });
})();
