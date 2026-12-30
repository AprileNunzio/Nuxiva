(() => {
  const SLACK = 1;
  const rank = (c) => (c.inst.fullscreen ? 4 : c.inst.takeover ? 3 : c.inst.urgent ? 2 : 0) * 1000 + (c.inst.essential ? 500 : 0) + (c.inst.priority || 0);
  const box = (c) => ({ x: c.x || 0, y: c.y || 0, w: c.w || 0, h: c.el.offsetHeight || 0 });
  const meets = (a, b) => a.x < b.x + b.w - SLACK && b.x < a.x + a.w - SLACK && a.y < b.y + b.h - SLACK && b.y < a.y + a.h - SLACK;
  const shown = (c) => !c.el.classList.contains("hidden") && !c.el.classList.contains("fullscreen") && !c.el.classList.contains("leave") && c.placed;

  function collisions(cards) {
    const live = cards.filter(shown), found = [];
    for (let i = 0; i < live.length; i++) {
      for (let j = i + 1; j < live.length; j++) if (meets(box(live[i]), box(live[j]))) found.push([live[i], live[j]]);
    }
    return found;
  }

  function evict(cards) {
    const out = [];
    for (let pairs = collisions(cards); pairs.length; pairs = collisions(cards)) {
      const [a, b] = pairs[0], loser = rank(a) < rank(b) ? a : b;
      loser.el.classList.add("hidden");
      loser.evicted = true;
      out.push(loser);
    }
    return out;
  }

  function sweep(cards) {
    const keep = new Set(cards.map((c) => c.el));
    const host = cards.length ? cards[0].el.parentNode : null;
    if (!host) return 0;
    const stray = [...host.children].filter((e) => e.dataset && e.dataset.key && !keep.has(e) && !e.classList.contains("leave"));
    stray.forEach((e) => e.remove());
    return stray.length;
  }

  function enforce(cards, relayout) {
    sweep(cards);
    const found = collisions(cards);
    if (!found.length) return { settled: true, evicted: [] };
    if (!enforce.retry) {
      enforce.retry = true;
      found.forEach(([a, b]) => { a.dirty = true; b.dirty = true; });
      relayout();
      return { settled: false, evicted: [] };
    }
    enforce.retry = false;
    return { settled: true, evicted: evict(cards) };
  }
  enforce.retry = false;

  let frame = 0;
  function after(cards, relayout) {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(() => requestAnimationFrame(() => enforce(cards, relayout)));
  }

  window.NuxivaDeskGuard = Object.freeze({ sweep, collisions, evict, enforce, after, meets, rank });
})();
