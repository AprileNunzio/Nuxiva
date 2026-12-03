import sys
import tempfile
import unittest
from pathlib import Path

for p in (str(Path(__file__).resolve().parents[1]), str(Path(__file__).resolve().parents[1] / "backend")):
    if p not in sys.path:
        sys.path.insert(0, p)

from agenti.update_center import reconcile
from agenti.nodes.registry import Registry

NOW = 100000.0


def base(**over):
    data = {"current": "5.8.10", "mesh": "5.8.26", "mesh_since": 1000.0, "verified": True, "busy": False,
            "failures": 0, "last_attempt": None, "now": NOW}
    data.update(over)
    return data


class PlanTest(unittest.TestCase):
    def check(self, data, action, reason=None):
        for result in (reconcile.plan(data), reconcile._py_plan(data)):
            self.assertEqual(result["action"], action)
            if reason:
                self.assertEqual(result["reason"], reason)

    def test_aligned_ahead_behind(self):
        self.check(base(current="5.8.26"), "none", "aligned")
        self.check(base(current="5.8.27"), "hold", "ahead_of_mesh")
        self.check(base(), "align", "behind_mesh")
        self.assertEqual(reconcile.plan(base())["target"], "5.8.26")

    def test_numeric_order(self):
        self.check(base(current="5.8.9", mesh="5.8.10"), "align")
        self.check(base(current="5.8.10", mesh="5.8.9"), "hold", "ahead_of_mesh")

    def test_refusals(self):
        self.check(base(verified=False), "hold", "unverified")
        self.check(base(busy=True), "hold", "busy")
        self.check(base(mesh=None), "hold", "mesh_unknown")
        self.check(base(mesh="x.y"), "hold", "version_invalid")
        self.check(base(mesh_since=NOW - 10), "hold", "mesh_not_stable")

    def test_backoff_and_block(self):
        self.check(base(failures=2, last_attempt=NOW - 10), "hold", "backoff")
        self.check(base(failures=2, last_attempt=NOW - 5000), "align")
        self.check(base(failures=5, last_attempt=1.0), "hold", "blocked_after_failures")


class TrackTest(unittest.TestCase):
    def test_failures_counted_once_per_error_and_reset(self):
        node = {"version": "5.8.10", "update": {"state": "failed", "last_error": {"code": "x", "at": 500}}}
        reconcile.track(node, "5.8.26", NOW)
        reconcile.track(node, "5.8.26", NOW)
        self.assertEqual(node["reconcile"]["failures"], 1)
        node["update"]["last_error"]["at"] = 900
        reconcile.track(node, "5.8.26", NOW)
        self.assertEqual(node["reconcile"]["failures"], 2)
        node["version"] = "5.8.26"
        reconcile.track(node, "5.8.26", NOW)
        self.assertEqual(node["reconcile"]["failures"], 0)

    def test_for_node_waits_while_updating(self):
        node = {"version": "5.8.10", "update": {"state": "downloading"}}
        result = reconcile.for_node(node, {"version": "5.8.26", "since": 1.0}, NOW)
        self.assertEqual((result["action"], result["reason"]), ("hold", "busy"))


class MeshVersionTest(unittest.TestCase):
    def test_since_changes_only_with_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            file = Path(tmp) / "mesh.json"
            first = reconcile.mesh_version(file, "5.8.26", 100.0)
            again = reconcile.mesh_version(file, "5.8.26", 900.0)
            newer = reconcile.mesh_version(file, "5.8.27", 950.0)
        self.assertEqual(first["since"], again["since"])
        self.assertEqual(newer["since"], 950.0)


if __name__ == "__main__":
    unittest.main()
