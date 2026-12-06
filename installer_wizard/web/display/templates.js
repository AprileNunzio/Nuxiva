(() => {
  const KEY = "nuxiva.display.template";
  const BASE = "/static/display/templates/";
  const ID = /^[a-z][a-z0-9_]{1,31}$/;
  const registry = new Map();
  const manifests = new Map();
  let index = { default: "jarvis", templates: [] };
  let current = "";
  let ticket = 0;
  let assets = [];
  let mounted = null;

  const stored = () => {
    const q = new URLSearchParams(location.search).get("template");
    if (q && ID.test(q)) { try { localStorage.setItem(KEY, q); } catch (err) {} return q; }
    try { const v = localStorage.getItem(KEY); return v && ID.test(v) ? v : ""; } catch (err) { return ""; }
  };
  const getJson = async (path) => {
    const res = await fetch(path, { credentials: "same-origin", cache: "no-cache" });
    if (!res.ok) throw new Error(`${path} ${res.status}`);
    return res.json();
  };
  const ready = () => (document.readyState === "loading" ? new Promise((r) => document.addEventListener("DOMContentLoaded", r, { once: true })) : Promise.resolve());
  const load = (el) => new Promise((resolve) => { el.addEventListener("load", resolve, { once: true }); el.addEventListener("error", resolve, { once: true }); document.head.appendChild(el); });

  const unmount = () => {
    if (mounted) { try { mounted.unmount && mounted.unmount(); } catch (err) { console.warn("template unmount:", err); } mounted = null; }
    assets.forEach((el) => el.remove());
    assets = [];
    registry.delete(current);
  };
  const mountNow = async (id) => {
    const impl = registry.get(id);
    if (!impl || mounted) return;
    await ready();
    if (current !== id) return;
    mounted = impl;
    try { impl.mount && impl.mount(); } catch (err) { console.warn("template mount:", err); }
  };
  const gate = (id) => {
    document.querySelectorAll("[data-template-only]").forEach((el) => { el.hidden = el.dataset.templateOnly !== id; });
  };
  const activate = async (want) => {
    const id = index.templates.includes(want) ? want : index.default;
    if (id === current) return id;
    const mine = ++ticket;
    unmount();
    current = id;
    document.documentElement.dataset.template = id;
    const manifest = manifests.get(id) || await getJson(`${BASE}${id}/template.json`).catch(() => ({}));
    manifests.set(id, manifest);
    if (mine !== ticket) return id;
    const css = document.createElement("link");
    css.rel = "stylesheet";
    css.href = `${BASE}${id}/template.css`;
    assets.push(css);
    await load(css);
    if (manifest.script) {
      const js = document.createElement("script");
      js.src = `${BASE}${id}/template.js`;
      js.async = true;
      assets.push(js);
      await load(js);
    }
    if (mine !== ticket) return id;
    await ready();
    document.body.dataset.template = id;
    gate(id);
    mountNow(id);
    window.dispatchEvent(new CustomEvent("nuxiva-template", { detail: { id } }));
    return id;
  };
  const register = (id, impl) => {
    if (!ID.test(id) || !impl) return;
    registry.set(id, impl);
    if (id === current) mountNow(id);
  };
  const set = (id) => {
    if (!ID.test(String(id))) return Promise.resolve(current);
    try { localStorage.setItem(KEY, id); } catch (err) {}
    return activate(id);
  };
  const lang = () => ((document.documentElement.lang || navigator.language || "it").slice(0, 2).toLowerCase());
  const label = (m, key, id) => (m && m[key] && (m[key][lang()] || m[key].it || m[key].en)) || id;
  const bind = async () => {
    await ready();
    const select = document.getElementById("template-pref");
    if (!select) return;
    const hint = document.getElementById("template-hint");
    const paint = () => {
      const m = manifests.get(select.value);
      if (hint) hint.textContent = label(m, "description", "");
    };
    for (const id of index.templates) {
      if (!manifests.has(id)) manifests.set(id, await getJson(`${BASE}${id}/template.json`).catch(() => ({})));
      const opt = document.createElement("option");
      opt.value = id;
      opt.textContent = label(manifests.get(id), "name", id);
      select.appendChild(opt);
    }
    select.value = current;
    paint();
    select.addEventListener("change", async (e) => { await set(e.target.value); e.target.value = current; paint(); });
    window.addEventListener("nuxiva-template", () => { select.value = current; paint(); });
  };
  const start = async () => {
    try { index = await getJson(`${BASE}index.json`); } catch (err) { index = { default: "classico", templates: ["classico"] }; }
    index.templates = (index.templates || []).filter((t) => ID.test(t));
    await activate(stored() || index.default);
    bind();
  };
  window.addEventListener("storage", (e) => { if (e.key === KEY && e.newValue && ID.test(e.newValue)) activate(e.newValue); });
  window.NuxivaTemplates = Object.freeze({ register, set, get: () => current, list: () => index.templates.slice() });
  start();
})();
