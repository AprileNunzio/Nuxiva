(() => {
  const FOREGROUND = 90;
  const LEVELS = new Set(["min", "std", "max"]);

  const foreground = (inst) => Boolean(inst.takeover || inst.urgent || inst.intent || inst.fullscreen || (Number(inst.priority) || 0) >= FOREGROUND);
  const capacity = (W) => (W < 700 ? 2 : W < 1200 ? 3 : 5);

  function level(inst, crowded) {
    const forced = window.NuxivaDeskMode && window.NuxivaDeskMode.level(inst);
    if (LEVELS.has(forced)) return forced;
    if (foreground(inst)) return "max";
    if (inst.essential) return "std";
    return crowded ? "min" : "std";
  }

  function apply(cards, W) {
    const optional = cards.filter((c) => !foreground(c.inst) && !c.inst.essential && !c.el.classList.contains("hidden"));
    const crowded = optional.length > capacity(W);
    for (const card of cards) {
      const next = level(card.inst, crowded);
      if (LEVELS.has(next) && card.el.dataset.density !== next) { card.el.dataset.density = next; card.dirty = true; }
    }
  }

  window.NuxivaDeskDensity = Object.freeze({ apply, level, foreground });
})();
