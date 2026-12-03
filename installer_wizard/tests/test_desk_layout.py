import shutil
import subprocess
import unittest
from pathlib import Path

DESK = Path(__file__).resolve().parents[1] / "web" / "display" / "desk.js"
GRID = Path(__file__).resolve().parents[1] / "web" / "display" / "desk_grid.js"
CSS = Path(__file__).resolve().parents[1] / "web" / "display" / "widgets_hud.css"


class LayoutSourceTest(unittest.TestCase):
    def test_widgets_are_borderless(self):
        rule = CSS.read_text().split("}")[0]
        for token in ("border: 0", "background: none", "backdrop-filter: none", "box-shadow: none"):
            self.assertIn(token, rule)

    def test_normal_widgets_distribute_across_columns_without_overlap(self):
        source = DESK.read_text()
        self.assertIn("colTops", source)
        self.assertIn("cols = Math.max(1", source)
        self.assertIn("colTops[chosen] = y + h + GAP", source)

    def test_lateral_first_and_center_keepout(self):
        source, grid = DESK.read_text(), GRID.read_text()
        self.assertIn("NuxivaDeskGrid.pack", source)
        self.assertIn("wings(W, M, GAP, LEVELS[k])", grid)
        self.assertIn("fit(grid, tops, h, bottom, obstacles, GAP)", grid)
        self.assertIn("hooks.onStage(stage)", source)

    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_grid_never_overlaps_and_fills_outside_first(self):
        script = """
global.window = {};
require(process.argv[1]);
const G = window.NuxivaDeskGrid;
for (const W of [1024, 1920, 2560, 3840]) {
  const H = 1080, GAP = 14, TOP = 124, BOTTOM = H - 104, grid = G.wings(W, 26, GAP), tops = grid.xs.map(() => TOP);
  const pinned = [{ x: W - 320, y: 110, w: 300, h: 220 }], placed = [];
  const first = G.fit(grid, tops, 100, BOTTOM, pinned, GAP);
  if (![0, grid.xs.length - 1].includes(first.i)) throw new Error("not outer first " + W);
  for (let n = 0; n < 40; n++) {
    const h = 80 + (n * 53) % 220, spot = G.fit(grid, tops, h, BOTTOM, pinned.concat(placed), GAP);
    if (!spot) continue;
    const r = { x: grid.xs[spot.i], y: spot.y, w: grid.colW, h };
    for (const o of pinned.concat(placed)) if (r.x < o.x + o.w && o.x < r.x + r.w && r.y < o.y + o.h && o.y < r.y + r.h) throw new Error("overlap " + W);
    if (r.y + h > BOTTOM || r.x < 0 || r.x + r.w > W) throw new Error("outside " + W);
    placed.push(r); tops[spot.i] = r.y + h + GAP;
  }
  const leftEdge = Math.max(...grid.xs.filter((x) => x < W / 2).map((x) => x + grid.colW));
  const rightEdge = Math.min(...grid.xs.filter((x) => x > W / 2));
  if (rightEdge - leftEdge < 250) throw new Error("center too small " + W);
}
"""
        done = subprocess.run(["node", "-e", script, str(GRID)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)

    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_rotation_keeps_steady_cards_first_and_cycles_the_rest(self):
        script = """
global.window = {};
require(process.argv[1]);
const R = window.NuxivaDeskGrid.rotate, keep = (c) => c.s;
const list = [{ n: "a" }, { n: "u", s: true }, { n: "b" }, { n: "c" }];
const names = (o) => R(list, o, keep).map((c) => c.n).join("");
if (names(0) !== "uabc" || names(1) !== "ubca" || names(4) !== "ubca" || names(-1) !== "ucab") throw new Error(names(1));
if (R([{ n: "x", s: true }], 3, keep).length !== 1) throw new Error("fixed");
"""
        done = subprocess.run(["node", "-e", script, str(GRID)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)
        self.assertIn("NuxivaDeskGrid.rotate(normal, 0, steady)", DESK.read_text(encoding="utf-8"))

    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_pack_densifies_and_never_goes_beyond_the_screen(self):
        script = """
global.window = {};
require(process.argv[1]);
const G = window.NuxivaDeskGrid;
const H = 1080, GAP = 14, TOP = 124, BOTTOM = H - 104;
const measureAll = (list, w) => new Map(list.map((c) => [c, Math.round(c.base * 300 / w)]));
for (const W of [1280, 1920, 3840]) {
  let previous = -1;
  for (const n of [3, 12, 30, 80, 300]) {
    const order = Array.from({ length: n }, (_, i) => ({ base: 90 + (i * 37) % 160 }));
    const pinned = [{ x: W - 320, y: 110, w: 300, h: 220 }];
    const { spots, level } = G.pack({ order, W, M: 26, GAP, top: TOP, bottom: BOTTOM, obstacles: pinned, measureAll });
    if (n <= 12 && spots.length !== n) throw new Error("missing " + W + " " + n);
    if (spots.length > n) throw new Error("too many " + W + " " + n);
    if (level < previous) throw new Error("less dense with more widgets " + W + " " + n);
    previous = level;
    const boxes = pinned.concat(spots);
    for (let a = 0; a < boxes.length; a++) for (let b = a + 1; b < boxes.length; b++) {
      const p = boxes[a], q = boxes[b];
      if (p.x < q.x + q.w && q.x < p.x + p.w && p.y < q.y + q.h && q.y < p.y + p.h) throw new Error("overlap " + W + " " + n);
    }
    if (spots.some((s) => s.x < 0 || s.x + s.w > W || s.y < TOP)) throw new Error("outside " + W + " " + n);
    if (spots.some((s) => s.y + s.h > BOTTOM)) throw new Error("beyond the screen " + W + " " + n);
  }
  if (previous !== G.LEVELS.length - 1) throw new Error("300 widgets should reach the densest level " + W);
}
"""
        done = subprocess.run(["node", "-e", script, str(GRID)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)

    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_syntax(self):
        done = subprocess.run(["node", "--check", str(DESK)], capture_output=True, text=True)
        self.assertEqual(done.returncode, 0, done.stderr)


if __name__ == "__main__":
    unittest.main()
