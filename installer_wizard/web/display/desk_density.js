(() => {
  const FOREGROUND = 90;
  const LEVELS = new Set(["min", "std", "max"]);

  const foreground = (inst) => Boolean(inst.takeover || inst.urgent || inst.intent || inst.fullscreen || (Number(inst.priority) || 0) >= FOREGROUND);
  const capacity = (W) => {
    const slots = window.nuxivaGovernor && Number(window.nuxivaGovernor.capacity);
    const screen = W < 700 ? 2 : W < 1200 ? 3 : 5;
    return slots > 0 ? Math.max(1, Math.min(screen, slots)) : screen;
  };
  // Higher score = more worth keeping at full size: priority first, then what the person last touched or what changed most recently.
  const score = (inst) => (Number(inst.priority) || 0) + (inst.essential ? 40 : 0) + (inst.pos ? 15 : 0) + Math.min(10, (Number(inst.refreshed_at) || 0) % 10);

  function level(inst, crowded) {
    const forced = window.NuxivaDeskMode && window.NuxivaDeskMode.level(inst);
    if (LEVELS.has(forced)) return forced;
    if (foreground(inst)) return "max";
    if (inst.essential) return "std";
    return crowded ? "min" : "std";
  }

  function apply(cards, W) {
    const optional = cards.filter((c) => !foreground(c.inst) && !c.inst.essential && !c.el.classList.contains("hidden"));
    const room = capacity(W);
    const keep = new Set(optional.slice().sort((a, b) => score(b.inst) - score(a.inst)).slice(0, room).map((c) => c.inst.key));
    for (const card of cards) {
      const next = level(card.inst, optional.length > room && !keep.has(card.inst.key));
      if (LEVELS.has(next) && card.el.dataset.density !== next) { card.el.dataset.density = next; card.dirty = true; }
      // A reduced widget stays on screen but stops painting live effects, which saves CPU/GPU on small devices.
      card.el.classList.toggle("eco", next === "min" && !foreground(card.inst));
    }
  }

  window.NuxivaDeskDensity = Object.freeze({ apply, level, foreground, score });
})();
