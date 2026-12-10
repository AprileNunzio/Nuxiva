import asyncio
import json
import os
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.image.studio import StudioFailure, run_studio, studio_ready
from server.features.agent_tools.image.tool import generate_image_with_text

FAKE = """
import json, os, sys, time
job = json.loads(sys.stdin.read())
mode = os.environ.get("NUXIVA_STUDIO_ENDPOINT", "")
path = os.path.join(job["out_dir"], job["stem"] + "_0.png")
if mode == "sleep":
    time.sleep(5)
if mode == "fail":
    print(json.dumps({"status": "error", "error": "studio.error.busy"}))
    sys.exit(2)
if mode == "outside":
    path = "/etc/passwd"
else:
    data = b"\\x89PNG\\r\\n\\x1a\\nDATA" if mode != "badmagic" else b"<html>nope</html>"
    with open(path, "wb") as handle:
        handle.write(data)
print(json.dumps({"status": "success", "files": [{"path": path, "mime": "image/png", "bytes": 12}]}))
"""


class TestImageStudio(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.root = Path(self.tmp.name)
        self.binary = self.root / "fake-studio"
        self.binary.write_text(f"#!{sys.executable}\n" + textwrap.dedent(FAKE))
        self.binary.chmod(stat.S_IRWXU)
        self.out = self.root / "out"
        self.out.mkdir()

    def tearDown(self):
        self.tmp.cleanup()

    def run_mode(self, mode, timeout=10.0):
        job = {"model": "m", "prompt": "p", "size": "1:1", "out_dir": str(self.out), "stem": "img"}
        return asyncio.run(run_studio(str(self.binary), mode, "k" * 20, job, timeout))

    def test_success_is_verified(self):
        files = self.run_mode("ok")
        self.assertEqual(files[0]["mime"], "image/png")
        self.assertTrue(files[0]["path"].startswith(str(self.out)))

    def test_failures_are_reported(self):
        cases = {
            "fail": "studio.error.busy",
            "outside": "studio.reply.untrusted_path",
            "badmagic": "studio.reply.bad_media",
        }
        for mode, code in cases.items():
            with self.assertRaises(StudioFailure) as raised:
                self.run_mode(mode)
            self.assertEqual(raised.exception.code, code)

    def test_timeout_kills_process(self):
        with self.assertRaises(StudioFailure) as raised:
            self.run_mode("sleep", timeout=0.5)
        self.assertEqual(raised.exception.code, "studio.timeout")

    def test_missing_binary(self):
        with self.assertRaises(StudioFailure) as raised:
            asyncio.run(run_studio("relative/bin", "e", "k", {"out_dir": str(self.out)}, 1.0))
        self.assertEqual(raised.exception.code, "studio.binary_missing")

    def test_ready_requires_all_settings(self):
        self.assertFalse(studio_ready("", "k", "m"))
        self.assertFalse(studio_ready("e", None, "m"))
        self.assertTrue(studio_ready("e", "k", "m"))

    def test_tool_not_configured_without_engine(self):
        with mock.patch.object(settings, "NUXIVA_STUDIO_ENDPOINT", ""):
            result = asyncio.run(generate_image_with_text("un faro"))
        self.assertEqual(result["status"], "not_configured")
        self.assertIs(result["performed"], False)
        self.assertNotIn("filepath", result)

    def test_tool_generates_real_file(self):
        patches = {
            "NUXIVA_STUDIO_ENDPOINT": "ok",
            "NUXIVA_STUDIO_KEY": "k" * 20,
            "NUXIVA_STUDIO_IMAGE_MODEL": "flux2-klein-4b",
            "NUXIVA_STUDIO_BIN": str(self.binary),
            "DATA_DIR": str(self.root),
        }
        with mock.patch.multiple(settings, **patches):
            result = asyncio.run(generate_image_with_text("un faro", aspect_ratio="16:9"))
        self.assertEqual(result["status"], "success")
        self.assertTrue(os.path.isfile(result["filepath"]))
        self.assertEqual(result["aspect_ratio"], "16:9")
        self.assertEqual(json.dumps(result["bytes"]), str(os.path.getsize(result["filepath"])))


if __name__ == "__main__":
    unittest.main()
