(() => {
  const TONES = new Set(["ok", "warn", "bad"]);
  const clean = (value, max = 160) => (typeof value === "string" ? value : "").replace(/[\u0000-\u001F\u007F]/g, " ").replace(/\s+/g, " ").trim().slice(0, max);

  function say(impl, data, ctx) {
    if (!impl || typeof impl.headline !== "function") return { text: "", tone: "" };
    try {
      const out = impl.headline(data, ctx);
      if (typeof out === "string") return { text: clean(out), tone: "" };
      if (out && typeof out === "object") {
        return { text: clean(out.text), tone: TONES.has(out.tone) ? out.tone : "", ack: out.ack === true, sig: clean(out.sig, 400), mag: Number.isFinite(Number(out.mag)) ? Number(out.mag) : 0 };
      }
    } catch (err) {
      console.warn("headline non disponibile", err);
    }
    return { text: "", tone: "" };
  }

  function node(card) {
    let hero = card.el.querySelector(":scope > .ws");
    if (hero && hero.tagName !== "DIV") { hero.remove(); hero = null; }
    if (!hero) {
      hero = document.createElement("div");
      hero.className = "ws";
      card.el.insertBefore(hero, card.el.firstChild);
    }
    return hero;
  }

  function apply(card, ctx) {
    const inst = card.inst;
    if (!inst || !inst.simple) return;
    const title = clean(ctx.t("simple_title"), 60) || clean(inst.name, 60);
    const line = say(card.impl, inst.data, ctx);
    card.el.classList.add("simple", "simple-open");
    card.el.classList.remove("simple-collapsed");
    const id = card.inst.id;
    const ack = line.ack ? window.NuxivaDeskAck : null;
    let alert = Boolean(line.text) && (line.tone === "warn" || line.tone === "bad");
    const old = card.el.querySelector(":scope > .ws");
    if (ack && !alert) ack.forget(id);
    if (ack && alert && ack.done(id, line.sig, line.mag)) alert = false;
    if (!alert) {
      if (ack) ack.release(id);
      if (old) old.remove();
      return;
    }
    const hero = node(card);
    hero.dataset.say = line.tone;
    hero.setAttribute("role", "status");
    hero.innerHTML = `<span class="ws-text"><span class="ws-title">${ctx.esc(title)}</span>`
      + `<span class="ws-say say-${line.tone}">${ctx.esc(line.text)}</span></span>`
      + (ack ? `<button type="button" class="ws-ack">${ctx.esc(ctx.tc("ack_button"))}</button>` : "");
    if (ack) {
      ack.track(id, { card, ctx, sig: line.sig, mag: line.mag });
      hero.querySelector(".ws-ack").addEventListener("click", (event) => {
        event.stopPropagation();
        if (ack.confirm(id)) ctx.speak(ctx.tc("ack_done"));
      });
    }
  }

  function forget(key) {
    if (window.NuxivaDeskAck) window.NuxivaDeskAck.releaseKey(key);
  }

  window.NuxivaDeskSimple = Object.freeze({ apply, forget });
})();
