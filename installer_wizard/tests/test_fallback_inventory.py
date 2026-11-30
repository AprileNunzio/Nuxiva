import importlib.util
import unittest
from pathlib import Path

SCRIPT = Path(__file__).resolve().parents[2] / "scripts" / "ci" / "fallback_inventory.py"
spec = importlib.util.spec_from_file_location("fallback_inventory", SCRIPT)
inventory = importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)


class FallbackInventoryTest(unittest.TestCase):
    def test_call_pattern_finds_the_area_name(self):
        self.assertEqual(inventory.CALL.findall('native_core.python_fallback("chat.addressee")'), ["chat.addressee"])
        self.assertEqual(inventory.CALL.findall("native_core.python_fallback( 'ear.vote' )"), ["ear.vote"])

    def test_security_areas_are_marked_sensitive(self):
        self.assertTrue(inventory.SENSITIVE.search("auth"))
        self.assertTrue(inventory.SENSITIVE.search("origin"))
        self.assertFalse(inventory.SENSITIVE.search("music.lyrics"))

    def test_real_inventory_is_well_formed_and_sorted_safe_first(self):
        rows = inventory.inventory()
        self.assertGreater(len(rows), 20)
        for row in rows:
            self.assertEqual(set(row), {"area", "file", "line", "sensitive", "parity_tests"})
        flags = [r["sensitive"] for r in rows]
        self.assertEqual(flags, sorted(flags))

    def test_render_reports_removal_candidates(self):
        text = inventory.render([
            {"area": "a", "file": "x.py", "line": 1, "sensitive": False, "parity_tests": ["t"]},
            {"area": "b", "file": "y.py", "line": 2, "sensitive": True, "parity_tests": ["t"]},
        ])
        self.assertIn("totale 2", text)
        self.assertIn("(non sensibili con test di parità) 1", text)


if __name__ == "__main__":
    unittest.main()
