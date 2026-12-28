(() => {
  const STORE = "nuxiva-desk-ack";
  const ID = /^[a-z0-9][a-z0-9_-]{1,40}$/;
  const MAX_SIG = 400;
  const live = new Map();

  const read = () => {
    try {
      const raw = JSON.parse(window.localStorage.getItem(STORE) || "{}");
      return raw && typeof raw === "object" && !Array.isArray(raw) ? raw : {};
    } catch {
      return {};
    }
  };

  const write = (state) => {
    try { window.localStorage.setItem(STORE, JSON.stringify(state)); } catch { return; }
  };

  const fold = (text) => String(text || "").normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase().replace(/[^\p{L}\p{N}\s]/gu, " ").replace(/\s+/g, " ").trim();

  const done = (id, sig, mag) => {
    if (!ID.test(id)) return false;
    const hit = read()[id];
    return Boolean(hit) && typeof hit === "object" && hit.sig === sig && Number(mag || 0) <= Number(hit.mag || 0);
  };

  const remember = (id, sig, mag) => {
    if (!ID.test(id) || typeof sig !== "string") return;
    const state = read();
    state[id] = { sig: sig.slice(0, MAX_SIG), mag: Number.isFinite(Number(mag)) ? Number(mag) : 0 };
    write(state);
  };

  const forget = (id) => {
    const state = read();
    if (!(id in state)) return;
    delete state[id];
    write(state);
  };

  function confirmOne(id) {
    const entry = live.get(id);
    if (!entry) return false;
    remember(id, entry.sig, entry.mag);
    const hero = entry.card.el.querySelector(":scope > .ws");
    if (hero) hero.remove();
    live.delete(id);
    return true;
  }

  function confirmAll(ctx) {
    const ids = [...live.keys()];
    const count = ids.filter(confirmOne).length;
    if (count && ctx) ctx.speak(ctx.tc("ack_done"));
    return count;
  }

  function track(id, entry) {
    live.set(id, entry);
  }

  function release(id) {
    live.delete(id);
  }

  function releaseKey(key) {
    for (const [id, entry] of live) if (entry.card.inst.key === key) live.delete(id);
  }

  function phrases(ctx) {
    return String(ctx.tc("ack_phrases") || "").split("|").map(fold).filter(Boolean);
  }

  function matches(text, ctx) {
    const said = fold(text);
    if (!said || said.length > 80) return false;
    return phrases(ctx).some((p) => said === p || (said.includes(p) && said.length <= p.length + 24));
  }

  function bindVoice() {
    const D = window.NuxivaDisplay;
    if (!D || typeof D.ask !== "function" || D.ask.acked) return;
    const next = D.ask;
    const wrapped = async (text, ...rest) => {
      const first = live.values().next().value;
      if (first && matches(text, first.ctx) && confirmAll(first.ctx)) return undefined;
      return next(text, ...rest);
    };
    wrapped.acked = true;
    D.ask = wrapped;
  }

  window.addEventListener("DOMContentLoaded", bindVoice);
  window.addEventListener("load", bindVoice);

  window.NuxivaDeskAck = Object.freeze({ done, forget, track, release, releaseKey, confirm: confirmOne, confirmAll, matches, bindVoice });
})();
