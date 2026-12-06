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
        raw = {"desktop": {"preset": "griglia", "zones": {"c1": [{"c": "home", "m": "max"}, {"c": "home"}, {"c": "x"}], "zz": [{"c": "work"}]},
                           "over": {"ok_1": {"m": "min", "z": "c9", "h": True}, "BAD id": {"m": "min"}}},
               "mobile": {"preset": "nope"}}
        out = dl.clean_layout(raw)
        self.assertEqual(out["desktop"]["zones"], {"c1": [{"c": "home", "m": "max"}], "c2": [], "c3": []})
        self.assertEqual(out["desktop"]["over"], {"ok_1": {"m": "min", "h": True}})
        self.assertEqual(out["mobile"]["preset"], "pila")

    def test_custom_roundtrip_and_resolve(self):
        dl.save_custom(self.base, "mio_1", "  Mio  ", {"desktop": {"preset": "pannello"}})
        self.assertEqual(dl.load_custom(self.base)["mio_1"]["name"], "Mio")
        template, layout = dl.resolve(self.base, "custom:mio_1")
        self.assertEqual((template, layout["desktop"]["preset"]), ("personale", "pannello"))
        self.assertEqual(dl.resolve(self.base, "custom:missing"), ("", None))
        self.assertEqual(dl.resolve(self.base, "../../etc"), ("", None))
        dl.delete_custom(self.base, "mio_1")
        self.assertEqual(dl.load_custom(self.base), {})

    def test_invalid_slug_rejected(self):
        with self.assertRaises(ValueError):
            dl.save_custom(self.base, "../x", "n", {})


if __name__ == "__main__":
    unittest.main()
