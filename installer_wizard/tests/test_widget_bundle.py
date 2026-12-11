import tempfile
import unittest
from pathlib import Path

from agenti.desktop import bundle
from tests.agent_tree import AGENTS


class WidgetBundleTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name)
        (self.folder / "widget.js").write_text("register(value);\n", encoding="utf-8")

    def tearDown(self):
        self.tmp.cleanup()

    def test_single_file_widget_is_served_untouched(self):
        self.assertEqual(bundle.script(self.folder), b"register(value);\n")

    def test_parts_share_one_private_scope_before_the_entry(self):
        (self.folder / "parts").mkdir()
        (self.folder / "parts" / "b.js").write_text("const value = 2;\n", encoding="utf-8")
        (self.folder / "parts" / "a.js").write_text("const base = 1;\n", encoding="utf-8")
        text = bundle.text(self.folder)
        self.assertTrue(text.startswith("(() => {\n"))
        self.assertTrue(text.rstrip().endswith("})();"))
        self.assertLess(text.index("base"), text.index("value = 2"))
        self.assertLess(text.index("value = 2"), text.index("register"))

    def test_symlinked_parts_are_ignored(self):
        outside = self.folder.parent / f"{self.folder.name}-outside.js"
        outside.write_text("leak();\n", encoding="utf-8")
        self.addCleanup(outside.unlink)
        (self.folder / "parts").mkdir()
        (self.folder / "parts" / "x.js").symlink_to(outside)
        self.assertNotIn("leak", bundle.text(self.folder))

    def test_too_many_parts_are_refused(self):
        (self.folder / "parts").mkdir()
        for index in range(bundle.MAX_PARTS + 1):
            (self.folder / "parts" / f"{index:02}.js").write_text("", encoding="utf-8")
        with self.assertRaises(bundle.BundleError):
            bundle.script(self.folder)

    def test_missing_entry_yields_nothing(self):
        (self.folder / "widget.js").unlink()
        self.assertIsNone(bundle.script(self.folder))

    def test_whiteboard_bundle_holds_painter_and_mount(self):
        text = bundle.text(AGENTS / "whiteboard" / "widget" / "lavagna")
        self.assertIn("function paint(", text)
        self.assertIn('NuxivaDesk.register("lavagna"', text)


if __name__ == "__main__":
    unittest.main()
