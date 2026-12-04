(() => {
  const MIN_CUTOFF = 1.4;
  const BETA = 0.02;
  const D_CUTOFF = 1.0;

  const alpha = (cutoff, dt) => 1 / (1 + 1 / (2 * Math.PI * cutoff) / dt);

  function axis() {
    const st = { x: null, dx: 0, t: 0 };
    return (value, now) => {
      if (st.x === null) {
        Object.assign(st, { x: value, dx: 0, t: now });
        return value;
      }
      const dt = Math.max(0.001, (now - st.t) / 1000);
      st.t = now;
      const rate = (value - st.x) / dt;
      st.dx += alpha(D_CUTOFF, dt) * (rate - st.dx);
      const cutoff = MIN_CUTOFF + BETA * Math.abs(st.dx);
      st.x += alpha(cutoff, dt) * (value - st.x);
      return st.x;
    };
  }

  function point() {
    let fx = axis();
    let fy = axis();
    return {
      feed: (p, now) => ({ x: fx(p.x, now), y: fy(p.y, now) }),
      reset: () => { fx = axis(); fy = axis(); },
    };
  }

  window.NuxivaHoloSmooth = Object.freeze({ point });
})();
