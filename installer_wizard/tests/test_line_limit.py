import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
SPEC = importlib.util.spec_from_file_location("line_limit", ROOT / "scripts" / "ci" / "line_limit.py")
line_limit = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(line_limit)


class LineLimitTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.patch = mock.patch.object(line_limit, "ROOT", self.root)
        self.patch.start()

    def tearDown(self):
        self.patch.stop()
        self.tmp.cleanup()

    def write(self, name: str, data: bytes) -> Path:
        path = self.root / name
        path.write_bytes(data)
        return Path(name)

    def test_json_and_data_files_count_like_code(self):
        self.assertTrue(line_limit.is_text(self.write("data.json", b'{"a": 1}\n' * 3)))
        self.assertTrue(line_limit.is_text(self.write("page.html", "<p>caffè</p>\n".encode())))

    def test_binary_files_are_skipped(self):
        self.assertFalse(line_limit.is_text(self.write("icon.png", b"\x89PNG\r\n\x1a\n\0\0\0")))
        self.assertFalse(line_limit.is_text(self.write("blob.bin", bytes(range(128, 256)) * 4)))

    def test_exemption_needs_a_known_reason(self):
        exempt = self.root / "exempt.txt"
        exempt.write_text("a.lock lockfile\nb.json because-i-said-so\n", encoding="utf-8")
        with mock.patch.object(line_limit, "EXEMPT_FILE", exempt):
            rules, problems = line_limit.exemptions()
        self.assertEqual(rules, {"a.lock": "lockfile"})
        self.assertEqual(len(problems), 1)

    def test_repository_respects_the_limit(self):
        self.patch.stop()
        try:
            self.assertEqual(line_limit.main(), 0)
        finally:
            self.patch.start()


if __name__ == "__main__":
    unittest.main()
