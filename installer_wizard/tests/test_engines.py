import json
import tempfile
import unittest
from pathlib import Path

from agenti.engines import choose, contract, registry, scoring

CPU = scoring.Environment(gpu_gb=0, cores=2, ram_gb=4, network=False)
GPU = scoring.Environment(gpu_gb=16, cores=8, ram_gb=32, network=False)


def manifest(**over) -> dict:
    base = {"schema": 1, "id": "demo", "title": {"it": "a", "en": "b", "fr": "c", "es": "d"}, "summary": "A demo engine.",
            "produces": ["scene"], "needs": {"gpu_gb": 0, "cores": 1, "ram_gb": 1, "network": False}, "latency_ms": 100,
            "fidelity": 0.5, "interactive": True, "converts_to": [], "entry": "agenti.demo"}
    base.update(over)
    return base


class ManifestTest(unittest.TestCase):
    def test_shipped_engines_are_valid_and_complete(self):
        engines = registry.discover()
        self.assertEqual({"hologram", "solid3d", "real3d", "video", "widget"} - set(engines), set())
        for engine in engines.values():
            self.assertTrue(set(engine.converts_to) <= set(engines))

    def test_bad_manifests_are_rejected(self):
        for over in ({"id": "Bad Id"}, {"fidelity": 2}, {"latency_ms": 0}, {"entry": "../x"}, {"produces": "scene"},
                     {"title": {"it": "a"}}, {"needs": {"network": "no"}}, {"schema": 2}, {"summary": "x" * 500}):
            with self.assertRaises(contract.ManifestError, msg=str(over)):
                contract.parse(manifest(**over))

    def test_folder_name_must_match_id_and_broken_ones_are_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            for name, data in (("demo", manifest()), ("other", manifest(id="demo")), ("broken", {"schema": 9})):
                (root / name).mkdir()
                (root / name / "engine.json").write_text(json.dumps(data), encoding="utf-8")
            self.assertEqual(list(registry.discover(root)), ["demo"])


class ChoiceTest(unittest.TestCase):
    def setUp(self):
        self.engines = registry.discover()

    def test_hardware_decides_what_is_available(self):
        self.assertEqual(scoring.blockers(self.engines["real3d"], CPU), ["gpu", "cores", "ram"])
        self.assertEqual(scoring.blockers(self.engines["real3d"], GPU), [])
        rows = choose.rank(self.engines, CPU, {})
        self.assertEqual([r["id"] for r in rows if r["score"] == 0], ["real3d"])

    def test_a_gpu_prefers_fidelity_and_a_tight_deadline_prefers_speed(self):
        relaxed = scoring.Environment(gpu_gb=16, cores=8, ram_gb=32, deadline_ms=300_000)
        self.assertEqual(choose.pick(self.engines, relaxed, {}, ["hologram", "real3d"]), "real3d")
        tight = scoring.Environment(gpu_gb=16, cores=8, ram_gb=32, deadline_ms=2_000)
        self.assertEqual(choose.pick(self.engines, tight, {}, ["hologram", "real3d"]), "hologram")

    def test_learned_failures_lower_the_choice(self):
        relaxed = scoring.Environment(gpu_gb=16, cores=8, ram_gb=32, deadline_ms=300_000)
        success = {"real3d": 0.0}
        self.assertEqual(choose.pick(self.engines, relaxed, success, ["solid3d", "real3d"]), "solid3d")

    def test_unknown_proposals_fall_back_to_the_whole_catalog(self):
        self.assertIn(choose.pick(self.engines, CPU, {}, ["nonsense"]), self.engines)
        self.assertEqual(choose.pick({}, CPU, {}), None)

    def test_success_estimate_moves_toward_outcomes(self):
        up = scoring.update_success(None, True)
        down = scoring.update_success(None, False)
        self.assertGreater(up, scoring.PRIOR_SUCCESS)
        self.assertLess(down, scoring.PRIOR_SUCCESS)

    def test_switching_modes_follows_declared_conversions(self):
        self.assertEqual(registry.switch_path(self.engines, "hologram", "real3d"), ["hologram", "real3d"])
        self.assertEqual(registry.switch_path(self.engines, "real3d", "hologram"), ["real3d", "hologram"])
        self.assertEqual(registry.switch_path(self.engines, "video", "hologram"), [])
        self.assertEqual(registry.switch_path(self.engines, "hologram", "nope"), [])

    def test_description_for_the_planner_has_no_internal_paths(self):
        rows = registry.describe(self.engines, "it")
        self.assertEqual(len(rows), 5)
        self.assertTrue(all("entry" not in row for row in rows))


if __name__ == "__main__":
    unittest.main()
