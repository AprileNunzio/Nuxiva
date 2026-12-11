import asyncio
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.outbound_approvals import delivery, publish

SITE = "20261211-101010-abcdef12"


def run(coro):
    return asyncio.run(coro)


class PublishTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.build = Path(self.tmp.name, "build")
        self.www = Path(self.tmp.name, "www")
        patcher = mock.patch.dict(os.environ, {"NUXIVA_BUILD_DATA": str(self.build), "NUXIVA_SITES_ROOT": str(self.www)})
        patcher.start()
        self.addCleanup(patcher.stop)
        folder = self.build / "sites" / SITE
        folder.mkdir(parents=True)
        (folder / "index.html").write_text("<h1>ciao</h1>")
        (folder / "style.css").write_text("a{}")

    def test_publishes_atomically_and_keeps_history(self):
        payload = {"site_id": SITE, "files": ["index.html", "style.css"]}
        for _ in range(7):
            result = run(delivery.deliver_site("https://x.example", payload))
            self.assertTrue(result["performed"], result)
        self.assertEqual(len(os.listdir(self.www / SITE / "releases")), publish.KEEP)
        current = self.www / SITE / "current"
        self.assertTrue(current.is_symlink())
        self.assertEqual((current / "index.html").read_text(), "<h1>ciao</h1>")
        self.assertEqual(oct((current / "index.html").stat().st_mode & 0o777), "0o644")

    def test_rejects_traversal_symlinks_and_mismatch(self):
        for bad in ("../x", "20261211-1-ab", ""):
            self.assertEqual(run(delivery.deliver_site("t", {"site_id": bad}))["reason"], "site_invalid_site_id")
        self.assertEqual(run(delivery.deliver_site("t", {"site_id": "20261211-111111-abcdef12"}))["reason"], "site_build_missing")
        self.assertEqual(run(delivery.deliver_site("t", {"site_id": SITE, "files": ["index.html"]}))["reason"], "site_files_mismatch")
        os.symlink("/etc/passwd", self.build / "sites" / SITE / "leak.txt")
        self.assertEqual(run(delivery.deliver_site("t", {"site_id": SITE}))["reason"], "site_unsafe_entry")

    def test_webapp_tree_is_copied(self):
        folder = self.build / "webapps" / SITE / "src"
        folder.mkdir(parents=True)
        (folder / "main.rs").write_text("fn main(){}")
        (self.build / "webapps" / SITE / "Dockerfile").write_text("FROM scratch")
        result = run(delivery.deliver_site("t", {"project_id": SITE, "stack": "rust"}))
        self.assertTrue(result["performed"], result)
        self.assertEqual(result["files"], 2)
        self.assertTrue((self.www / SITE / "current" / "src" / "main.rs").is_file())
