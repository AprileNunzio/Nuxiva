const assert = require("assert");

const listeners = {};
const canvas = {
  clientWidth: 800, clientHeight: 600, tabIndex: -1,
  classList: { add() {}, remove() {} },
  getBoundingClientRect: () => ({ left: 0, top: 0, width: 800, height: 600 }),
  setPointerCapture() {}, releasePointerCapture() {}, hasPointerCapture: () => true,
  addEventListener: (name, fn) => { listeners[name] = fn; }, removeEventListener() {},
};
global.window = {};
require("../../web/display/holo_view/touch.js");

const calls = { adjust: [], tap: [], doubleTap: 0, reset: 0 };
window.NuxivaHoloTouch.attach(canvas, {
  adjust: (d) => calls.adjust.push(d), tap: (p) => calls.tap.push(p), doubleTap: () => { calls.doubleTap += 1; }, reset: () => { calls.reset += 1; },
});

const ev = (id, x, y, extra = {}) => ({ pointerId: id, clientX: x, clientY: y, pointerType: "touch", button: 0, preventDefault() {}, ...extra });

assert.strictEqual(canvas.tabIndex, 0);

listeners.pointerdown(ev(1, 100, 100));
listeners.pointermove(ev(1, 220, 100));
assert.ok(calls.adjust.at(-1).yaw > 0.3);
listeners.pointerup(ev(1, 220, 100));
assert.strictEqual(calls.tap.length, 0);

listeners.pointerdown(ev(1, 300, 300));
listeners.pointerup(ev(1, 300, 300));
assert.strictEqual(calls.tap.length, 1);
listeners.pointerdown(ev(1, 302, 301));
listeners.pointerup(ev(1, 302, 301));
assert.strictEqual(calls.doubleTap, 1);

const before = calls.adjust.length;
listeners.pointerdown(ev(1, 300, 300));
listeners.pointerdown(ev(2, 400, 300));
listeners.pointermove(ev(2, 500, 300));
assert.ok(calls.adjust.length > before);
assert.ok(calls.adjust.at(-1).zoom > 1 && calls.adjust.at(-1).zoom <= 1.25);
listeners.pointerup(ev(2, 500, 300));
listeners.pointerup(ev(1, 300, 300));

listeners.wheel({ deltaY: -100, deltaMode: 0, preventDefault() {} });
assert.ok(calls.adjust.at(-1).zoom > 1);

listeners.keydown({ key: "ArrowLeft", preventDefault() {} });
assert.ok(calls.adjust.at(-1).yaw < 0);
listeners.keydown({ key: "0", preventDefault() {} });
assert.strictEqual(calls.reset, 1);

listeners.pointerdown(ev(5, 10, 10, { pointerType: "mouse", button: 2 }));
const n = calls.adjust.length;
listeners.pointermove(ev(5, 90, 10));
assert.strictEqual(calls.adjust.length, n);
console.log("ok");
