const assert = require("assert");

const made = [];
const el = () => {
  const node = { children: [], style: {}, hidden: false, listeners: {}, textContent: "", className: "",
    append(...c) { this.children.push(...c); }, appendChild(c) { this.children.push(c); },
    addEventListener(n, f) { this.listeners[n] = f; } };
  made.push(node);
  return node;
};
global.document = { createElement: el };
global.window = {};

class Vec2 { set(x, y) { this.x = x; this.y = y; } }
class Vec3 { project() { this.x = 0; this.y = 0; this.z = 0.5; } }
let nextHit = null;
global.THREE = {
  Vector2: Vec2, Vector3: Vec3,
  Raycaster: class { setFromCamera(p) { this.p = p; } intersectObjects(list) { return nextHit && list.includes(nextHit) ? [{ object: nextHit }] : []; } },
};
require("../../web/display/holo_view/select.js");

const color = () => ({ v: 0, clone() { return { v: this.v }; }, set(x) { this.v = x; }, copy(o) { this.v = o.v; } });
const holder = (name, group = "") => {
  const material = { emissive: color(), emissiveIntensity: 1 };
  const mesh = { material };
  return { visible: true, userData: { mesh, part: { name, label: name, info: `${name} info`, group } }, getWorldPosition() {} };
};
const a = holder("a", "g1");
const b = holder("b");
const c = holder("c", "g1");
const host = el();
const picker = window.NuxivaHoloSelect.create(THREE, {}, host, () => [a, b, c], (k) => k);

nextHit = a.userData.mesh;
assert.strictEqual(picker.tap(100, 100, 800, 600), a);
assert.strictEqual(picker.selected(), a);
assert.strictEqual(a.userData.mesh.material.emissive.v, 0x5ef2ff);
assert.strictEqual(host.children.length, 1);
picker.place(800, 600);
assert.ok(host.children[0].style.transform.startsWith("translate("));

picker.toggleIsolate();
assert.strictEqual(b.visible, false);
assert.strictEqual(c.visible, true);
assert.strictEqual(picker.isolated(), true);
nextHit = null;
picker.tap(5, 5, 800, 600);
assert.strictEqual(picker.selected(), null);
assert.strictEqual(b.visible, true);
assert.strictEqual(c.visible, true);
assert.strictEqual(a.userData.mesh.material.emissive.v, 0);
assert.strictEqual(host.children[0].hidden, true);

nextHit = b.userData.mesh;
picker.tap(1, 1, 800, 600);
nextHit = a.userData.mesh;
picker.tap(2, 2, 800, 600);
assert.strictEqual(b.userData.mesh.material.emissive.v, 0);
assert.strictEqual(a.userData.mesh.material.emissive.v, 0x5ef2ff);
const guess = holder("g");
guess.userData.part.hypothesis = true;
const gh = el();
const gp = window.NuxivaHoloSelect.create(THREE, {}, gh, () => [guess], (k) => k);
nextHit = guess.userData.mesh;
gp.tap(1, 1, 800, 600);
const card = gh.children[0];
const tag = card.children.find((n) => n.className === "holo-callout-tag");
assert.strictEqual(tag.hidden, false);
assert.strictEqual(tag.textContent, "holo_hypothesis");
nextHit = a.userData.mesh;
assert.strictEqual(a.userData.part.hypothesis, undefined);

console.log("ok");
