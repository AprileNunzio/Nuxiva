(() => {
    const BASE = "/static/display/templates/";
  const ID = /^[a-z][a-z0-9_]{1,31}$/;
  const registry = new Map();
  const manifests = new Map();
  let index = { default: "futuristico", templates: [] };
  let current = "";
  let ticket = 0;
  let assets = [];
  let mounted = null;

  const preview = () => {
    const q = new URLSearchParams(location.search).get("template");
    return q && ID.test(q) ? q : "";
  };
  let settings = { template: "", template_layout: null };
  const fetchSettings = async () => {
    try {
      const res = await getJson("/api/system/display-settings");
      const s = res && res.settings;
      if (!s || typeof s !== "object") return false;
      const next = { template: typeof s.template === "string" ? s.template : "", template_layout: s.template_layout && typeof s.template_layout === "object" ? s.template_layout : null };
      const changed = JSON.stringify(next) !== JSON.stringify(settings);
      settings = next;
      return changed;
    } catch (err) { return false; }
  };
  const wanted = () => preview() || settings.template || index.default;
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
    const FILE = /^[a-z0-9_]{1,40}\.(css|js)$/;
    const pick = (list, fallback, ext) => (Array.isArray(list) ? list : fallback).filter((n) => typeof n === "string" && FILE.test(n) && n.endsWith(ext));
    for (const name of pick(manifest.styles, ["template.css"], ".css")) {
      const css = document.createElement("link");
      css.rel = "stylesheet";
      css.href = `${BASE}${id}/${name}`;
      assets.push(css);
      await load(css);
    }
    for (const name of pick(manifest.scripts, manifest.script ? ["template.js"] : [], ".js")) {
      const js = document.createElement("script");
      js.src = `${BASE}${id}/${name}`;
      assets.push(js);
      await load(js);
      if (mine !== ticket) return id;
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
  const set = (id) => (ID.test(String(id)) ? activate(id) : Promise.resolve(current));
  const POLL = 20000;
  const refresh = async () => {
    if (!(await fetchSettings())) return;
    window.dispatchEvent(new CustomEvent("nuxiva-template-settings"));
    await activate(wanted());
  };
  const start = async () => {
    try { index = await getJson(`${BASE}index.json`); } catch (err) { index = { default: "classico", templates: ["classico"] }; }
    index.templates = (index.templates || []).filter((t) => ID.test(t));
    await fetchSettings();
    await activate(wanted());
    setInterval(refresh, POLL);
    document.addEventListener("visibilitychange", () => { if (!document.hidden) refresh(); });
  };
  window.NuxivaTemplates = Object.freeze({ register, set, get: () => current, list: () => index.templates.slice(), layout: () => settings.template_layout });
  start();
})();
