import asyncio
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.webapp import tool as webapp
from server.features.agent_tools.webapp.tool import WebappBuilderTool, make_webapp

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-webapp"

SITE = {
    "title": "Officina Nord",
    "pages": [{"slug": "index", "title": "Home", "blocks": [{"kind": "hero", "heading": "Riparazioni <rapide>"}]}],
}


class WebappBuilderTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def run_tool(self, binary, name="officina-nord", stack="rust", site=SITE, publish=False):
        with mock.patch.object(settings, "NUXIVA_WEBAPP_BIN", binary), mock.patch.object(settings, "DATA_DIR", self.tmp.name):
            return asyncio.run(make_webapp(name, stack, site, publish))

    def test_manifest_lists_every_stack(self):
        manifest = WebappBuilderTool().manifest
        self.assertEqual(manifest.id, "build_webapp")
        self.assertEqual(manifest.parameters["properties"]["stack"]["enum"], ["react_ts", "php", "python", "rust", "java"])

    def test_unknown_stack_is_refused(self):
        result = self.run_tool("/nonexistent", stack="cobol")
        self.assertEqual(result["error"], "webapp.error.invalid.stack")

    def test_missing_binary_leaves_no_folder(self):
        result = self.run_tool("/nonexistent/nuxiva-webapp")
        self.assertEqual(result["error"], "native.binary_missing")
        self.assertEqual(list((Path(self.tmp.name) / "webapps").iterdir()), [])

    @unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-webapp non compilato")
    def test_real_generation_for_every_stack(self):
        for stack, entry in [("react_ts", "src/App.tsx"), ("php", "public/index.php"), ("python", "app/main.py"), ("rust", "src/main.rs"), ("java", "pom.xml")]:
            result = self.run_tool(str(REAL_BIN), stack=stack)
            self.assertEqual(result["status"], "success", result)
            self.assertFalse(result["published"])
            self.assertFalse(result["compiled"])
            self.assertIn(entry, result["files"])
            self.assertTrue((Path(result["project_dir"]) / entry).is_file())

    @unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-webapp non compilato")
    def test_invalid_name_is_explained_and_cleaned(self):
        result = self.run_tool(str(REAL_BIN), name="Nome Sbagliato")
        self.assertEqual(result["error"], "webapp.error.invalid.name")
        self.assertIn("minuscole", result["hint"])
        self.assertEqual(list((Path(self.tmp.name) / "webapps").iterdir()), [])

    @unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-webapp non compilato")
    def test_publication_only_queues_approval(self):
        with mock.patch.object(webapp, "request_approval", return_value={"status": "pending_approval"}) as ask:
            result = self.run_tool(str(REAL_BIN), stack="python", publish=True)
        self.assertEqual(result["publication"]["status"], "pending_approval")
        self.assertEqual(ask.call_args.args[0].value, "site_publish")


if __name__ == "__main__":
    unittest.main()
