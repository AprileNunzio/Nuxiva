const assert = require("assert");

global.window = {};
const Col = class { constructor(v) { this.v = v; } set(v) { this.v = v; } };
const Obj = class { constructor() { this.children = []; this.rotation = { x: 0, z: 0 }; this.position = { y: 0 }; this.visible = true; this.userData = {}; }
  add(c) { this.children.push(c); } remove(c) { this.children = this.children.filter((x) => x !== c); } };
global.THREE = {
  Group: Obj, Mesh: class extends Obj { constructor(g, m) { super(); this.geometry = g; this.material = m; } },
  LineSegments: class extends Obj { constructor(g, m) { super(); this.geometry = g; this.material = m; } },
  RingGeometry: class {}, EdgesGeometry: class { dispose() { this.gone = true; } },
  MeshBasicMaterial: class { constructor(o) { Object.assign(this, o); this.color = new Col(o.color); } dispose() {} },
  LineBasicMaterial: class { constructor(o) { Object.assign(this, o); this.color = new Col(o.color); } dispose() { this.gone = true; } },
  Color: Col, DoubleSide: 2, AdditiveBlending: 2, NormalBlending: 1,
};
require("../../web/display/holo_view/hud.js");

const scene = new Obj();
scene.background = "bg";
const mesh = new THREE.Mesh({}, { transparent: false, opacity: 1, depthWrite: true, blending: 1, needsUpdate: false });
const holder = { userData: { mesh } };
let restyled = 0;
const hud = window.NuxivaHoloHud.create(THREE, scene, () => [holder], () => { restyled += 1; mesh.material.opacity = 1; });

assert.strictEqual(hud.style(), "solid");
assert.strictEqual(hud.set("hologram"), "hologram");
assert.ok(holder.userData.edges.visible);
assert.strictEqual(mesh.visible, true);
assert.ok(mesh.material.opacity < 0.3);
assert.notStrictEqual(scene.background, "bg");
assert.strictEqual(scene.children.length, 1);

hud.set("blueprint");
assert.strictEqual(mesh.visible, false);
assert.strictEqual(holder.userData.edges.material.color.v, 0x66ff9e);

hud.tick(0.5);
assert.notStrictEqual(scene.children[0].children[0].rotation.z, 0);

assert.strictEqual(hud.set("nonsense"), "solid");
assert.strictEqual(mesh.visible, true);
assert.strictEqual(holder.userData.edges.visible, false);
assert.strictEqual(scene.background, "bg");
assert.ok(restyled >= 1);
assert.strictEqual(mesh.material.opacity, 1);

assert.strictEqual(hud.next(), "hologram");
hud.drop();
assert.strictEqual(holder.userData.edges, null);
console.log("ok");
