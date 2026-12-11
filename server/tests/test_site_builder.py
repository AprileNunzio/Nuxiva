import asyncio
import os
import stat
import sys
import tempfile
import textwrap
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.site import builder
from server.features.agent_tools.site.tool import SiteBuilderTool, make_site

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-site"

SITE = {
    "title": "Studio Verde",
    "pages": [
        {"slug": "index", "title": "Home", "blocks": [
            {"kind": "hero", "heading": "Giardini <b>vivi</b>", "text": "Progetti su misura", "action": {"label": "Scrivici", "href": "contatti.html"}},
        ]},
        {"slug": "contatti", "title": "Contatti", "blocks": [{"kind": "contact", "email": "info@verde.example"}]},
    ],
}

FAKE = """
import json, os, sys
job = json.loads(sys.stdin.read())
if job["site"].get("bad"):
    print(json.dumps({"status": "error", "error": "site.error.invalid.title"}))
    sys.exit(2)
open(os.path.join(job["out_dir"], "index.html"), "w").write("<!DOCTYPE html>")
print(json.dumps({"status": "success", "files": [{"name": "index.html", "bytes": 15}], "pages": ["index"], "csp": "default-src 'none'"}))
"""


def fake_binary(folder: str) -> str:
    path = Path(folder) / "fake-site"
    path.write_text(f"#!{sys.executable}\n" + textwrap.dedent(FAKE))
    path.chmod(stat.S_IRWXU)
    return str(path)


class SiteBuilderTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def run_tool(self, site, binary, publish=False):
        with mock.patch.object(settings, "NUXIVA_SITE_BIN", binary), mock.patch.object(settings, "DATA_DIR", self.tmp.name):
            return asyncio.run(make_site(site, publish))

    def test_manifest_requires_a_site(self):
        manifest = SiteBuilderTool().manifest
        self.assertEqual(manifest.id, "build_site")
        self.assertEqual(manifest.parameters["required"], ["site"])

    def test_missing_binary_is_reported_honestly(self):
        result = self.run_tool(SITE, "/nonexistent/nuxiva-site")
        self.assertEqual(result["status"], "error")
        self.assertFalse(result["performed"])
        self.assertIn("installato", result["hint"])

    def test_build_writes_into_a_private_folder(self):
        result = self.run_tool(SITE, fake_binary(self.tmp.name))
        self.assertEqual(result["status"], "success")
        self.assertFalse(result["published"])
        folder = Path(result["site_dir"])
        self.assertEqual(folder.parent, Path(self.tmp.name).resolve() / "sites")
        self.assertEqual(stat.S_IMODE(folder.stat().st_mode), 0o700)
        self.assertTrue((folder / "index.html").is_file())
        self.assertNotIn("publication", result)

    def test_invalid_site_cleans_up_and_explains(self):
        result = self.run_tool({**SITE, "bad": True}, fake_binary(self.tmp.name))
        self.assertEqual(result["error"], "site.error.invalid.title")
        self.assertIn("title", result["hint"])
        self.assertEqual(list((Path(self.tmp.name) / "sites").iterdir()), [])

    def test_publication_only_queues_an_approval(self):
        with mock.patch.object(builder, "request_approval", return_value={"status": "pending_approval", "performed": False}) as ask:
            result = self.run_tool({**SITE, "base_url": "https://verde.example"}, fake_binary(self.tmp.name), publish=True)
        self.assertFalse(result["published"])
        self.assertEqual(result["publication"]["status"], "pending_approval")
        channel, target, summary, payload = ask.call_args.args
        self.assertEqual(channel.value, "site_publish")
        self.assertEqual(target, "https://verde.example")
        self.assertEqual(payload["files"], ["index.html"])

    def test_non_object_site_is_refused(self):
        self.assertEqual(asyncio.run(make_site("ciao"))["error"], "site.not_object")

    @unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-site non compilato")
    def test_real_binary_builds_a_safe_site(self):
        result = self.run_tool(SITE, str(REAL_BIN))
        self.assertEqual(result["status"], "success", result)
        names = [f["name"] for f in result["files"]]
        self.assertEqual(names, ["index.html", "contatti.html", "style.css", "robots.txt"])
        html = Path(result["entry"]).read_text()
        self.assertIn("Giardini &lt;b&gt;vivi&lt;/b&gt;", html)
        self.assertNotIn("<script", html)
        self.assertIn("Content-Security-Policy", html)


if __name__ == "__main__":
    unittest.main()
