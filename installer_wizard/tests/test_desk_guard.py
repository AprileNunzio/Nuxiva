import shutil
import subprocess
import unittest
from pathlib import Path

DISPLAY = Path(__file__).resolve().parents[1] / "web" / "display"
GUARD = DISPLAY / "desk_guard.js"

SCRIPT = """
global.window = {};
global.requestAnimationFrame = (f) => f();
global.cancelAnimationFrame = () => {};
require(process.argv[1]);
const G = window.NuxivaDeskGuard;
let seed = 12345;
const rnd = () => (seed = (seed * 1664525 + 1013904223) % 4294967296) / 4294967296;
const card = (i) => {
  const cls = new Set();
  return { x: Math.floor(rnd() * 600), y: Math.floor(rnd() * 400), w: 80 + Math.floor(rnd() * 300), placed: true,
    inst: { priority: Math.floor(rnd() * 100), essential: rnd() < 0.2, urgent: rnd() < 0.1, takeover: false, fullscreen: false },
    el: { offsetHeight: 20 + Math.floor(rnd() * 300), classList: { add: (c) => cls.add(c), contains: (c) => cls.has(c), remove: (c) => cls.delete(c) } } };
};
for (let round = 0; round < 500; round++) {
  const cards = Array.from({ length: 1 + Math.floor(rnd() * 14) }, (_, i) => card(i));
  let calls = 0;
  const first = G.enforce(cards, () => { calls++; });
  if (G.collisions(cards).length === 0 && !first.settled) throw new Error("unsettled without collisions");
  const second = first.settled ? first : G.enforce(cards, () => { calls++; });
  if (G.collisions(cards).length !== 0) throw new Error("overlap survives round " + round);
  if (!second.settled) throw new Error("never settles");
  if (calls > 1) throw new Error("relayout storm");
  const keep = cards.filter((c) => !c.el.classList.contains("hidden"));
  if (keep.length === 0) throw new Error("everything evicted");
}
const top = { x: 0, y: 0, w: 100, placed: true, inst: { priority: 10, urgent: true }, el: { offsetHeight: 100, classList: new Set() } };
const low = { x: 50, y: 50, w: 100, placed: true, inst: { priority: 99 }, el: { offsetHeight: 100, classList: new Set() } };
for (const c of [top, low]) { const s = c.el.classList; c.el.classList = { add: (k) => s.add(k), contains: (k) => s.has(k), remove: (k) => s.delete(k) }; }
G.evict([top, low]);
if (!low.el.classList.contains("hidden") || top.el.classList.contains("hidden")) throw new Error("urgent must win");
"""


class DeskGuardTest(unittest.TestCase):
    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_no_overlap_survives_for_any_hostile_layout(self):
        run = subprocess.run(["node", "-e", SCRIPT, str(GUARD)], capture_output=True, text=True, timeout=60)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_guard_is_loaded_before_the_desk_and_called_after_every_layout(self):
        html = (DISPLAY / "display.html").read_text(encoding="utf-8")
        self.assertLess(html.index("desk_guard.js"), html.index("desk.js"))
        self.assertIn("NuxivaDeskGuard.after(current, scheduleLayout)", (DISPLAY / "desk.js").read_text(encoding="utf-8"))

    def test_a_slow_widget_script_cannot_create_a_second_card_for_the_same_key(self):
        source = (DISPLAY / "desk.js").read_text(encoding="utf-8")
        after = source.index("impl = await load(inst)")
        self.assertIn("card = cards.get(inst.key);", source[after:after + 200])

    @unittest.skipUnless(shutil.which("node"), "node assente")
    def test_sweep_removes_orphaned_duplicates(self):
        script = """
global.window = {}; global.requestAnimationFrame = (f) => f(); global.cancelAnimationFrame = () => {};
require(process.argv[1]);
const mk = (key, leave) => ({ dataset: { key }, classList: { contains: (c) => leave && c === 'leave' }, removed: false, remove() { this.removed = true; } });
const a = mk('k'), orphan = mk('k'), leaving = mk('z', true);
const host = { children: [a, orphan, leaving] };
a.parentNode = host;
const n = window.NuxivaDeskGuard.sweep([{ el: a }]);
if (n !== 1 || !orphan.removed || a.removed || leaving.removed) throw new Error('sweep wrong');
"""
        run = subprocess.run(["node", "-e", script, str(GUARD)], capture_output=True, text=True, timeout=60)
        self.assertEqual(run.returncode, 0, run.stderr)

    def test_focus_tag_never_sits_on_the_mind_button(self):
        for name in ("futuristico", "personale"):
            css = (DISPLAY / "templates" / name / "template.css").read_text(encoding="utf-8")
            self.assertIn("left: max(72px,", css)
            self.assertIn("body:has(.mind.open) .ctx-tag", css)


if __name__ == "__main__":
    unittest.main()
