(() => {
  const D = window.NuxivaDisplay;
  const body = document.body;
  const MAX_PANELS = 4;
  const KEEP = new Set(["pair", "park", "keep"]);
  const state = { panels: [], timer: 0, card: null };

  const span = (count) => (count <= 1 ? 12 : count === 2 ? 6 : count === 3 ? 4 : 6);
  const kindOf = (panel) => String((panel && panel.type) || "");

  function merge(previous, fresh) {
    const incoming = (fresh || []).filter((p) => p && typeof p === "object");
    const kinds = new Set(incoming.map(kindOf));
    const kept = previous.filter((p) => !kinds.has(kindOf(p)));
    const all = [...kept, ...incoming].slice(-MAX_PANELS);
    return all.map((p) => ({ ...p, span: span(all.length) }));
  }

  function card() {
    if (state.card) return state.card;
    const el = document.createElement("div");
    el.className = "deck-answer";
    el.setAttribute("role", "status");
    el.setAttribute("aria-live", "polite");
    el.hidden = true;
    el.setAttribute("aria-label", PageText.t("web/display", "deck_answer_label"));
    el.addEventListener("pointerdown", () => hide());
    body.appendChild(el);
    state.card = el;
    return el;
  }

  function hide() {
    clearTimeout(state.timer);
    const el = state.card;
    if (!el || el.hidden) return;
    el.classList.remove("open");
    delete body.dataset.deckAnswer;
    body.style.removeProperty("--deck-h");
    if (D.fitStage) D.fitStage();
    setTimeout(() => { if (!el.classList.contains("open")) el.hidden = true; }, 320);
  }

  function sayVisible() {
    const say = document.getElementById("focus-say");
    if (!say || !body.classList.contains("focus") || body.classList.contains("stage-wide")) return false;
    const style = getComputedStyle(say);
    return style.display !== "none" && Number(style.opacity) > 0.4 && say.getBoundingClientRect().width > 0;
  }

  function show(reply) {
    const el = card();
    el.textContent = reply;
    el.hidden = false;
    requestAnimationFrame(() => {
      el.classList.add("open");
      body.dataset.deckAnswer = "open";
      body.style.setProperty("--deck-h", `${Math.ceil(el.getBoundingClientRect().height) + 12}px`);
      if (D.fitStage) D.fitStage();
    });
    clearTimeout(state.timer);
    state.timer = setTimeout(hide, Math.min(30000, Math.max(9000, 5000 + reply.length * 60)));
  }

  function prepare(ui) {
    const deck = ui && ui.deck;
    body.dataset.deckLayout = deck && deck.layout ? deck.layout : "solo";
    if (!deck) return ui;
    const keeps = KEEP.has(deck.stage);
    const staged = D.mode === "focus" && state.panels.length > 0;
    if (ui.mode !== "focus" && keeps && staged) return { ...ui, mode: "focus", keepStage: true };
    if (ui.mode === "focus" && keeps && staged) return { ...ui, layout: "grid", panels: merge(state.panels, ui.panels) };
    return ui;
  }

  function announce(reply, ui) {
    const text = typeof reply === "string" ? reply.trim() : "";
    if (!text) { hide(); return; }
    const forced = Boolean(ui && ui.deck && ui.deck.answer === "overlay");
    const settle = () => requestAnimationFrame(() => {
      if (forced || (body.classList.contains("focus") && !sayVisible())) show(text);
      else hide();
    });
    requestAnimationFrame(settle);
  }

  const render = D.renderStage;
  D.renderStage = (ui) => {
    state.panels = Array.isArray(ui && ui.panels) ? ui.panels.slice(-MAX_PANELS) : [];
    return render(ui);
  };
  const setMode = D.setMode;
  D.setMode = (mode) => {
    if (mode !== "focus") state.panels = [];
    return setMode(mode);
  };

  D.Deck = Object.freeze({ prepare, announce, hide, merge, get panels() { return state.panels; } });
})();
