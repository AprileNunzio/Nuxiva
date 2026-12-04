import asyncio
import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.software_hub import raster

PDF = (b"%PDF-1.1\n1 0 obj<</Type/Catalog/Pages 2 0 R>>endobj\n2 0 obj<</Type/Pages/Kids[3 0 R]/Count 1>>endobj\n"
       b"3 0 obj<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R>>endobj\n"
       b"4 0 obj<</Length 33>>stream\n0 0 1 rg 20 20 100 50 re f\nendstream\nendobj\n"
       b"trailer<</Root 1 0 R>>\n%%EOF\n")


def isolated() -> bool:
    program = shutil.which("unshare")
    return bool(program) and subprocess.run([program, "--net", "--", "true"], capture_output=True, check=False).returncode == 0


class SpecTest(unittest.TestCase):
    def test_shipped_specs_are_valid(self):
        self.assertEqual(raster.suffixes(), frozenset({".pdf", ".svg"}))

    def test_unsafe_specs_are_rejected(self):
        bad = {".pdf": {"binary": "/bin/sh", "argv": ["-c"], "out_ext": ".png"}}
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "r.json"
            path.write_text(json.dumps(bad))
            with mock.patch.object(raster, "SPEC", path):
                with self.assertRaises(ValueError):
                    raster.specs()


class ConvertTest(unittest.TestCase):
    def test_missing_converter_gives_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.pdf"
            path.write_bytes(PDF)
            with mock.patch.object(raster.shutil, "which", return_value=None):
                self.assertIsNone(asyncio.run(raster.to_png(path)))

    def test_unknown_type_gives_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.xyz"
            path.write_bytes(b"x")
            self.assertIsNone(asyncio.run(raster.to_png(path)))

    @unittest.skipUnless(shutil.which("pdftoppm") and isolated(), "pdftoppm o isolamento assenti")
    def test_pdf_first_page_becomes_png(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.pdf"
            path.write_bytes(PDF)
            data = asyncio.run(raster.to_png(path))
        self.assertIsNotNone(data)
        self.assertTrue(data.startswith(b"\x89PNG"))

    @unittest.skipUnless(shutil.which("pdftoppm") and isolated(), "pdftoppm o isolamento assenti")
    def test_broken_pdf_gives_nothing(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "a.pdf"
            path.write_bytes(b"not a pdf")
            self.assertIsNone(asyncio.run(raster.to_png(path)))

    def test_symlink_is_refused(self):
        with tempfile.TemporaryDirectory() as tmp:
            real = Path(tmp) / "real.pdf"
            real.write_bytes(PDF)
            link = Path(tmp) / "link.pdf"
            link.symlink_to(real)
            self.assertIsNone(asyncio.run(raster.to_png(link)))


if __name__ == "__main__":
    unittest.main()
