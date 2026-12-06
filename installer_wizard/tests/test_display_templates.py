import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / "backend"))

import display_layout as dl


class DisplayTemplatesTest(unittest.TestCase):
    def setUp(self):
        self.base = Path(tempfile.mkdtemp())

    def test_layout_is_sanitised(self):
        raw = {"desktop": {"grid": {"c": 6, "r": 4},
                           "areas": [{"id": "core", "x": 0, "y": 0, "w": 2, "h": 2}, {"id": "z1", "x": 1, "y": 1, "w": 2, "h": 2},
                                     {"id": "z2", "x": 2, "y": 0, "w": 4, "h": 4}, {"id": "z3", "x": 5, "y": 3, "w": 3, "h": 1}],
                           "zones": {"z2": [{"c": "home", "m": "max"}, {"c": "home"}, {"c": "x"}], "z1": [{"c": "work"}]},
                           "over": {"ok_1": {"m": "min", "z": "z9", "h": True}, "BAD id": {"m": "min"}}},
               "mobile": {"grid": {"c": 99, "r": 3}}}
        out = dl.clean_layout(raw)
        desktop = out["desktop"]
        self.assertEqual([a["id"] for a in desktop["areas"]], ["core", "z2"])
        self.assertEqual(desktop["zones"], {"z2": [{"c": "home", "m": "max"}]})
        self.assertEqual(desktop["over"], {"ok_1": {"m": "min", "h": True}})
        self.assertEqual(out["mobile"], dl.preset_side("mobile"))

    def test_layout_without_core_falls_back(self):
        raw = {"desktop": {"grid": {"c": 6, "r": 4}, "areas": [{"id": "z1", "x": 0, "y": 0, "w": 2, "h": 2}]}}
        self.assertEqual(dl.clean_layout(raw)["desktop"]["grid"], {"c": 12, "r": 8})

    def test_custom_roundtrip_and_resolve(self):
        dl.save_custom(self.base, "mio_1", "  Mio  ", {"desktop": {"grid": {"c": 12, "r": 8}, "areas": [{"id": "core", "x": 0, "y": 0, "w": 5, "h": 8}, {"id": "z1", "x": 5, "y": 0, "w": 7, "h": 8}]}})
        self.assertEqual(dl.load_custom(self.base)["mio_1"]["name"], "Mio")
        template, layout = dl.resolve(self.base, "custom:mio_1")
        self.assertEqual((template, len(layout["desktop"]["areas"])), ("personale", 2))
        self.assertEqual(dl.resolve(self.base, "custom:missing"), ("", None))
        self.assertEqual(dl.resolve(self.base, "../../etc"), ("", None))
        dl.delete_custom(self.base, "mio_1")
        self.assertEqual(dl.load_custom(self.base), {})

    def test_invalid_slug_rejected(self):
        with self.assertRaises(ValueError):
            dl.save_custom(self.base, "../x", "n", {})


if __name__ == "__main__":
    unittest.main()
