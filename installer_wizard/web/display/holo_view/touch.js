(() => {
  const ROTATE = 3.4;
  const PAN = 2.6;
  const WHEEL = 0.0016;
  const TAP_MS = 300;
  const TAP_PX = 9;
  const DOUBLE_MS = 360;
  const DOUBLE_PX = 28;
  const KEY_STEP = Math.PI / 12;
  const KEY_ZOOM = 1.15;
  const ZOOM_CLAMP = [0.8, 1.25];

  const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

  function attach(canvas, handlers) {
    const pointers = new Map();
    const st = { start: null, last: null, tap: null, span: 0, mid: null, moved: false };

    const size = () => Math.max(1, Math.min(canvas.clientWidth, canvas.clientHeight));
    const pair = () => [...pointers.values()].slice(0, 2);
    const spanOf = ([a, b]) => Math.hypot(a.x - b.x, a.y - b.y);
    const midOf = ([a, b]) => ({ x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 });

    function local(event) {
      const rect = canvas.getBoundingClientRect();
      return { x: event.clientX - rect.left, y: event.clientY - rect.top, w: rect.width, h: rect.height };
    }

    function begin(event) {
      if (event.pointerType === "mouse" && event.button !== 0) return;
      const p = local(event);
      pointers.set(event.pointerId, p);
      canvas.setPointerCapture(event.pointerId);
      if (pointers.size === 1) {
        st.start = { ...p, t: performance.now() };
        st.moved = false;
        st.last = p;
      } else if (pointers.size === 2) {
        const two = pair();
        st.span = spanOf(two);
        st.mid = midOf(two);
        st.moved = true;
      }
      canvas.classList.add("is-grabbing");
      event.preventDefault();
    }

    function move(event) {
      if (!pointers.has(event.pointerId)) return;
      const p = local(event);
      pointers.set(event.pointerId, p);
      const s = size();
      if (pointers.size >= 2) {
        const two = pair();
        const span = spanOf(two);
        const mid = midOf(two);
        const ratio = st.span > 0 ? clamp(span / st.span, ZOOM_CLAMP[0], ZOOM_CLAMP[1]) : 1;
        handlers.adjust({ zoom: ratio, px: ((mid.x - st.mid.x) / s) * PAN, py: (-(mid.y - st.mid.y) / s) * PAN });
        st.span = span;
        st.mid = mid;
        return;
      }
      const dx = p.x - st.last.x;
      const dy = p.y - st.last.y;
      if (!st.moved && Math.hypot(p.x - st.start.x, p.y - st.start.y) > TAP_PX) st.moved = true;
      if (st.moved) handlers.adjust({ yaw: (dx / s) * ROTATE, pitch: (dy / s) * ROTATE });
      st.last = p;
      event.preventDefault();
    }

    function finish(event) {
      if (!pointers.has(event.pointerId)) return;
      const p = pointers.get(event.pointerId);
      const wasSingle = pointers.size === 1;
      pointers.delete(event.pointerId);
      if (canvas.hasPointerCapture(event.pointerId)) canvas.releasePointerCapture(event.pointerId);
      if (pointers.size === 1) {
        st.last = pair()[0];
        st.start = { ...st.last, t: performance.now() };
        st.moved = true;
      }
      if (pointers.size === 0) canvas.classList.remove("is-grabbing");
      if (!wasSingle || st.moved || event.type === "pointercancel") return;
      const now = performance.now();
      if (now - st.start.t > TAP_MS) return;
      if (st.tap && now - st.tap.t < DOUBLE_MS && Math.hypot(p.x - st.tap.x, p.y - st.tap.y) < DOUBLE_PX) {
        st.tap = null;
        handlers.doubleTap(p);
        return;
      }
      st.tap = { x: p.x, y: p.y, t: now };
      handlers.tap(p);
    }

    function wheel(event) {
      const factor = Math.exp(-event.deltaY * WHEEL * (event.deltaMode === 1 ? 16 : 1));
      handlers.adjust({ zoom: clamp(factor, ZOOM_CLAMP[0], ZOOM_CLAMP[1]) });
      event.preventDefault();
    }

    function key(event) {
      const map = {
        ArrowLeft: { yaw: -KEY_STEP }, ArrowRight: { yaw: KEY_STEP }, ArrowUp: { pitch: -KEY_STEP }, ArrowDown: { pitch: KEY_STEP },
        "+": { zoom: KEY_ZOOM }, "=": { zoom: KEY_ZOOM }, "-": { zoom: 1 / KEY_ZOOM },
      };
      if (map[event.key]) handlers.adjust(map[event.key]);
      else if (event.key === "Enter" || event.key === " ") handlers.doubleTap(null);
      else if (event.key === "0" || event.key === "Escape") handlers.reset();
      else return;
      event.preventDefault();
    }

    canvas.tabIndex = 0;
    canvas.addEventListener("pointerdown", begin);
    canvas.addEventListener("pointermove", move);
    canvas.addEventListener("pointerup", finish);
    canvas.addEventListener("pointercancel", finish);
    canvas.addEventListener("wheel", wheel, { passive: false });
    canvas.addEventListener("keydown", key);
    canvas.addEventListener("contextmenu", (event) => event.preventDefault());

    return Object.freeze({
      detach() {
        canvas.removeEventListener("pointerdown", begin);
        canvas.removeEventListener("pointermove", move);
        canvas.removeEventListener("pointerup", finish);
        canvas.removeEventListener("pointercancel", finish);
        canvas.removeEventListener("wheel", wheel);
        canvas.removeEventListener("keydown", key);
        pointers.clear();
      },
    });
  }

  window.NuxivaHoloTouch = Object.freeze({ attach });
})();
