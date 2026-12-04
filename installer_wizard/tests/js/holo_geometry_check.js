const assert = require("assert");

global.window = {};
const log = [];
class Shape {
  constructor() { this.pts = []; }
  moveTo(x, y) { this.pts.push([x, y]); }
  lineTo(x, y) { this.pts.push([x, y]); }
}
global.THREE = {
  Vector2: class { constructor(x, y) { this.x = x; this.y = y; } },
  Shape,
  LatheGeometry: class { constructor(points, seg) { this.kind = "lathe"; this.points = points; this.seg = seg; } },
  ExtrudeGeometry: class { constructor(shape, opts) { this.kind = "extrude"; this.shape = shape; this.opts = opts; log.push(this); } translate() {} rotateX() {} },
  MeshPhysicalMaterial: class { constructor(o) { Object.assign(this, o); } },
  Color: class { convertSRGBToLinear() { return { clone() { return { multiplyScalar() { return this; } }; } }; } },
  Mesh: class { constructor(g, m) { this.geometry = g; this.material = m; this.scale = { set() {} }; } },
  Group: class { constructor() { this.position = { set() {} }; this.rotation = { set() {} }; } add() {} },
  DoubleSide: 2, FrontSide: 0,
};
require("../../web/display/holo_view/geometry.js");

const part = (extra) => ({ at: [0, 0, 0], half: [1, 2, 1], color: "#ffffff", rot: [0, 0, 0], ...extra });
const lathe = window.NuxivaHoloGeometry.build(THREE, part({ shape: "lathe", profile: [[0.2, -1], [1, 0], [0.5, 1]] }), "XYZ");
assert.strictEqual(lathe.userData.mesh.geometry.kind, "lathe");
assert.strictEqual(lathe.userData.mesh.geometry.points.length, 3);
assert.strictEqual(lathe.userData.mesh.geometry.points[1].x, 1);

const ext = window.NuxivaHoloGeometry.build(THREE, part({ shape: "extrude", profile: [[-1, -1], [1, -1], [1, 1]] }), "XYZ");
assert.strictEqual(ext.userData.mesh.geometry.kind, "extrude");
assert.strictEqual(ext.userData.mesh.geometry.shape.pts.length, 3);
assert.strictEqual(ext.userData.mesh.geometry.shape.pts[0][1], 1);
assert.strictEqual(ext.userData.mesh.geometry.opts.depth, 2);
console.log("ok");
