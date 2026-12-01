(() => {
  const MIN_COL = 230, MAX_COL = 380, MAX_PER_WING = 4;

  function wings(W, M, GAP) {
    const availW = W - 2 * M;
    const centerW = Math.max(260, Math.min(520, W * 0.28));
    const wingW = Math.max(MIN_COL, (availW - centerW - 2 * GAP) / 2);
    const per = Math.max(1, Math.min(MAX_PER_WING, Math.floor((wingW + GAP) / (MIN_COL + GAP))));
    const colW = Math.max(MIN_COL - 20, Math.min(MAX_COL, Math.floor((wingW - GAP * (per - 1)) / per)));
    const left = Array.from({ length: per }, (_, i) => M + i * (colW + GAP));
    const right = Array.from({ length: per }, (_, i) => W - M - colW - (per - 1 - i) * (colW + GAP));
    const xs = [...left, ...right];
    const order = [];
    for (let depth = 0; depth < per; depth++) order.push(depth, per * 2 - 1 - depth);
    return { xs, colW, order };
  }

  const overlaps = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;

  function settle(x, y, w, h, obstacles, gap) {
    let top = y, moved = true;
    while (moved) {
      moved = false;
      for (const o of obstacles) {
        if (overlaps({ x, y: top, w, h }, o)) { top = o.y + o.h + gap; moved = true; }
      }
    }
    return top;
  }

  function fit(grid, tops, h, bottom, obstacles, gap) {
    for (let k = 0; k < grid.order.length; k += 2) {
      const group = grid.order.slice(k, k + 2)
        .map((i) => ({ i, y: settle(grid.xs[i], tops[i], grid.colW, h, obstacles, gap) }))
        .filter((c) => c.y + h <= bottom);
      if (group.length) return group.reduce((a, b) => (b.y < a.y ? b : a));
    }
    return null;
  }

  function rotate(list, offset, keep) {
    const fixed = list.filter(keep), rest = list.filter((c) => !keep(c));
    if (!rest.length) return fixed;
    const k = ((offset % rest.length) + rest.length) % rest.length;
    return [...fixed, ...rest.slice(k), ...rest.slice(0, k)];
  }

  const PIN_GAP = 14;
  const hits = (a, b) => a.x < b.x + b.w + PIN_GAP && a.x + a.w + PIN_GAP > b.x && a.y < b.y + b.h + PIN_GAP && a.y + a.h + PIN_GAP > b.y;
  function clearSpot(want, blocked, box) {
    if (!blocked.some((b) => hits(want, b))) {
      if (want.x >= box.x0 && want.x + want.w <= box.x1 && want.y >= box.y0 && want.y + want.h <= box.y1) {
        return { x: want.x, y: want.y };
      }
    }
    const candidates = [];
    for (const o of blocked) {
      const opts = [
        { x: want.x, y: o.y + o.h + PIN_GAP },
        { x: want.x, y: o.y - want.h - PIN_GAP },
        { x: o.x + o.w + PIN_GAP, y: want.y },
        { x: o.x - want.w - PIN_GAP, y: want.y },
        { x: o.x, y: o.y + o.h + PIN_GAP },
        { x: o.x + o.w + PIN_GAP, y: o.y },
        { x: box.x0, y: o.y + o.h + PIN_GAP },
        { x: box.x1 - want.w, y: o.y + o.h + PIN_GAP },
      ];
      for (const p of opts) {
        if (p.x >= box.x0 && p.x + want.w <= box.x1 && p.y >= box.y0 && p.y + want.h <= box.y1) {
          if (!blocked.some((b) => hits({ x: p.x, y: p.y, w: want.w, h: want.h }, b))) {
            candidates.push(p);
          }
        }
      }
    }
    if (candidates.length) {
      candidates.sort((a, b) => Math.hypot(a.x - want.x, a.y - want.y) - Math.hypot(b.x - want.x, b.y - want.y));
      return candidates[0];
    }
    for (let y = box.y0; y <= box.y1 - want.h; y += 24) {
      for (let x = box.x0; x <= box.x1 - want.w; x += 24) {
        const test = { x, y, w: want.w, h: want.h };
        if (!blocked.some((b) => hits(test, b))) {
          return { x, y };
        }
      }
    }
    return null;
  }

  window.NuxivaDeskGrid = Object.freeze({ wings, fit, settle, rotate, hits, clearSpot, PIN_GAP });
})();
