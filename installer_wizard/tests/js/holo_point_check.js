const assert = require("assert");

global.window = {};
require("../../web/display/holo_view/smooth.js");
require("../../web/display/holo_view/gestures.js");

const flat = () => Array(21).fill(null).map(() => ({ x: 0.5, y: 0.5 }));
const pointing = (x, y) => {
  const h = flat();
  h[0] = { x, y: y + 0.4 };
  h[9] = { x, y: y + 0.1 };
  h[6] = { x, y: y + 0.2 };
  h[8] = { x, y };
  [[12, 10], [16, 14], [20, 18]].forEach(([tip, pip]) => {
    h[pip] = { x: x + 0.02, y: y + 0.25 };
    h[tip] = { x: x + 0.02, y: y + 0.36 };
  });
  h[4] = { x: x - 0.2, y: y + 0.3 };
  return h;
};

const g = window.NuxivaHoloGestures.create();
let out = g.feed([pointing(0.3, 0.4)], 0);
assert.strictEqual(out.gesture, "point");
assert.ok(Math.abs(out.point.x - 0.7) < 1e-6, "x is mirrored");
assert.strictEqual(out.select, null);
out = g.feed([pointing(0.3, 0.4)], 450);
assert.ok(out.dwell > 0.4 && out.dwell < 0.6);
out = g.feed([pointing(0.3, 0.4)], 950);
assert.ok(out.select && Math.abs(out.select.x - 0.7) < 0.02);
out = g.feed([pointing(0.3, 0.4)], 1200);
assert.strictEqual(out.select, null);
assert.strictEqual(out.dwell, 1);

out = g.feed([pointing(0.7, 0.4)], 1300);
assert.ok(out.dwell < 0.2, "moving restarts the dwell");
assert.strictEqual(out.select, null);

out = g.feed([], 1400);
assert.strictEqual(out.point, null);
const pinching = (x, y) => {
  const h = flat();
  h[0] = { x, y: y + 0.4 };
  h[9] = { x, y: y + 0.1 };
  h[4] = { x, y };
  h[8] = { x: x + 0.01, y };
  return h;
};
const grab = window.NuxivaHoloGestures.create();
out = grab.feed([pinching(0.5, 0.5)], 0);
assert.strictEqual(out.gesture, "rotate");
assert.strictEqual(out.move, null);
out = grab.feed([pinching(0.4, 0.5)], 40);
assert.ok(out.move && out.move.x > 0, "hand moving to lower x moves the part right on the mirrored screen");
out = grab.feed([pinching(0.4, 0.6)], 80);
assert.ok(out.move.y > 0, "hand moving down moves the part down");
grab.feed([], 120);
out = grab.feed([pinching(0.5, 0.5)], 160);
assert.strictEqual(out.move, null, "no stale movement after the hand left");

console.log("ok");
