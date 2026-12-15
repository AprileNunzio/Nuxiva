import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
for p in (str(ROOT), str(WIZARD), str(BACKEND)):
    if p not in sys.path:
        sys.path.insert(0, p)

import anatomy_scanner  # noqa: E402


class TestAnatomyScanner(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.user_dir = Path(self.tmp.name) / "algorithms"
        self.profile_file = Path(self.tmp.name) / "algorithm_profile.json"
        self._old_algos = os.environ.get("NUXIVA_ALGORITHMS_DIR")
        self._old_profile = os.environ.get("NUXIVA_ALGORITHM_PROFILE_FILE")
        os.environ["NUXIVA_ALGORITHMS_DIR"] = str(self.user_dir)
        os.environ["NUXIVA_ALGORITHM_PROFILE_FILE"] = str(self.profile_file)
        self.scanner = anatomy_scanner.AnatomyScanner(repo_root=ROOT, user_dir=self.user_dir)

    def tearDown(self):
        if self._old_algos is None:
            os.environ.pop("NUXIVA_ALGORITHMS_DIR", None)
        else:
            os.environ["NUXIVA_ALGORITHMS_DIR"] = self._old_algos
        if self._old_profile is None:
            os.environ.pop("NUXIVA_ALGORITHM_PROFILE_FILE", None)
        else:
            os.environ["NUXIVA_ALGORITHM_PROFILE_FILE"] = self._old_profile

    def test_scans_builtin_anatomical_slots_and_defaults(self):
        snap = self.scanner.scan()
        self.assertGreaterEqual(snap["counts"]["slots"], 15)
        self.assertEqual(snap["counts"]["errors"], 0)
        by_slot = {s["slot"]: s for s in snap["slots"]}
        self.assertIn("senses.vision.gesture", by_slot)
        self.assertIn("senses.hearing.denoise", by_slot)
        self.assertEqual(by_slot["senses.vision.gesture"]["default_algorithm"], "nuxiva_gesture_core")
        self.assertEqual(by_slot["senses.vision.gesture"]["active_algorithm"], "nuxiva_gesture_core")
        self.assertFalse(by_slot["senses.vision.gesture"]["is_custom"])

    def test_discovers_store_hand_gesture_algorithms_and_allows_selection(self):
        for algo_id, author in (
            ("algoritmo_mani_mario", "Mario"),
            ("algoritmo_mani_luca", "Luca"),
            ("algoritmo_mani_nunzio", "Nunzio"),
        ):
            manifest = anatomy_scanner.install_store_algorithm(
                {
                    "id": f"repo_community:{algo_id}",
                    "algorithm_id": algo_id,
                    "title": f"Mani {author}",
                    "description": f"Riconoscimento gesti di {author}",
                    "slot": "senses.vision.gesture",
                    "author": author,
                    "version": "1.0.0",
                    "language": "python",
                },
                user_dir=self.user_dir,
            )
            self.assertIsNotNone(manifest)

        snap = self.scanner.scan()
        gesture = next(s for s in snap["slots"] if s["slot"] == "senses.vision.gesture")
        ids = {a["id"] for a in gesture["algorithms"]}
        self.assertTrue({"nuxiva_gesture_core", "algoritmo_mani_mario", "algoritmo_mani_luca", "algoritmo_mani_nunzio"}.issubset(ids))
        self.assertEqual(gesture["active_algorithm"], "nuxiva_gesture_core")

        updated = self.scanner.select_algorithm("senses.vision.gesture", "algoritmo_mani_mario")
        gesture_after = next(s for s in updated["slots"] if s["slot"] == "senses.vision.gesture")
        self.assertEqual(gesture_after["active_algorithm"], "algoritmo_mani_mario")
        self.assertTrue(gesture_after["is_custom"])
        self.assertEqual(self.scanner.active_for("senses.vision.gesture")["id"], "algoritmo_mani_mario")

        reset = self.scanner.select_algorithm("senses.vision.gesture", "default")
        gesture_reset = next(s for s in reset["slots"] if s["slot"] == "senses.vision.gesture")
        self.assertEqual(gesture_reset["active_algorithm"], "nuxiva_gesture_core")
        self.assertFalse(gesture_reset["is_custom"])

        removed = anatomy_scanner.uninstall_store_algorithm("algoritmo_mani_luca", user_dir=self.user_dir)
        self.assertTrue(removed)
        snap_after_remove = self.scanner.scan()
        gesture_final = next(s for s in snap_after_remove["slots"] if s["slot"] == "senses.vision.gesture")
        self.assertNotIn("algoritmo_mani_luca", {a["id"] for a in gesture_final["algorithms"]})

    def test_profile_switching_changes_active_denoise(self):
        snap = self.scanner.set_profile("max_quality", clear_overrides=True)
        self.assertEqual(snap["active_profile"], "max_quality")
        denoise = next(s for s in snap["slots"] if s["slot"] == "senses.hearing.denoise")
        self.assertEqual(denoise["active_algorithm"], "deepfilternet")

        snap_lp = self.scanner.set_profile("low_power", clear_overrides=True)
        denoise_lp = next(s for s in snap_lp["slots"] if s["slot"] == "senses.hearing.denoise")
        self.assertEqual(denoise_lp["active_algorithm"], "nuxiva_spectral_gate")


if __name__ == "__main__":
    unittest.main()
