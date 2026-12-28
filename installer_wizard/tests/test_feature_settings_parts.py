import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "backend"))

from feature_settings_parts import MAX_PARTS, read_manifest, stamp
from tests.agent_tree import AGENTS


def write(path: Path, payload) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(json.dumps(payload), encoding="utf-8")


class SettingsPartsTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.dir = Path(self.tmp.name) / "demo"
        self.manifest = self.dir / "feature.json"
        write(self.manifest, {"id": "demo", "name": "Demo", "settings": [{"key": "A"}]})

    def tearDown(self):
        self.tmp.cleanup()

    def test_parts_follow_inline_settings_in_file_order(self):
        write(self.dir / "settings" / "20_b.json", [{"key": "C"}])
        write(self.dir / "settings" / "10_a.json", [{"key": "B"}])
        self.assertEqual([s["key"] for s in read_manifest(self.manifest)["settings"]], ["A", "B", "C"])

    def test_duplicate_keys_are_rejected(self):
        write(self.dir / "settings" / "10_a.json", [{"key": "A"}])
        with self.assertRaises(ValueError):
            read_manifest(self.manifest)

    def test_part_must_be_a_list(self):
        write(self.dir / "settings" / "10_a.json", {"key": "B"})
        with self.assertRaises(ValueError):
            read_manifest(self.manifest)

    def test_too_many_parts_are_rejected_but_stamp_still_works(self):
        for index in range(MAX_PARTS + 1):
            write(self.dir / "settings" / f"{index:03}.json", [{"key": f"K{index}"}])
        with self.assertRaises(ValueError):
            read_manifest(self.manifest)
        self.assertTrue(stamp(self.manifest))

    def test_symlinked_part_is_ignored(self):
        outside = Path(self.tmp.name) / "outside.json"
        write(outside, [{"key": "LEAK"}])
        (self.dir / "settings").mkdir()
        (self.dir / "settings" / "x.json").symlink_to(outside)
        self.assertEqual([s["key"] for s in read_manifest(self.manifest)["settings"]], ["A"])

    def test_stamp_changes_when_a_part_changes(self):
        part = self.dir / "settings" / "10_a.json"
        write(part, [{"key": "B"}])
        before = stamp(self.manifest)
        part.unlink()
        self.assertNotEqual(stamp(self.manifest), before)

    def test_ear_settings_load_complete(self):
        keys = [s["key"] for s in read_manifest(AGENTS / "ear" / "feature.json")["settings"]]
        self.assertEqual(len(keys), 62)
        self.assertEqual(keys[0], "NUXIVA_STT_DEVICE")
        self.assertEqual(keys[-1], "NUXIVA_EAR_JOURNAL_MAX_MB")


if __name__ == "__main__":
    unittest.main()
