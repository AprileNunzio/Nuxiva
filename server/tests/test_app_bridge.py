import asyncio
import json
import os
import shutil
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from server.config.env import settings
from server.features.agent_tools.app_bridge.runner import BridgeFailure, build_request, child_env, default_binary
from server.features.agent_tools.app_bridge.tool import AppBridgeTool, run_app_bridge

ROOT = Path(__file__).resolve().parents[2]
BINARY = ROOT / "native" / "target" / "debug" / "nuxiva-app-bridge"

DRAWING = {
    "units": "millimeters",
    "layers": [{"name": "WALLS", "color": 1}],
    "entities": [{"type": "line", "layer": "WALLS", "from": [0, 0], "to": [4000, 0]}],
}


class RequestValidationTest(unittest.TestCase):
    def test_rejects_unknown_apps_ops_and_projects(self):
        project = {"grant": "games", "path": "demo"}
        with self.assertRaises(BridgeFailure):
            build_request("photoshop", project, {"op": "probe"}, "plan")
        with self.assertRaises(BridgeFailure):
            build_request("godot", project, {"op": "shell", "cmd": "del"}, "plan")
        with self.assertRaises(BridgeFailure):
            build_request("godot", {"grant": "games", "path": "demo", "root": "C:/"}, {"op": "probe"}, "plan")
        with self.assertRaises(BridgeFailure):
            build_request("godot", project, {"op": "probe"}, "execute")
        self.assertEqual(build_request("ffmpeg", project, {"op": "media"}, "plan")["app"], "ffmpeg")
        self.assertEqual(build_request("godot", project, {"op": "probe"}, "run")["mode"], "run")

    def test_child_env_is_filtered(self):
        env = child_env("/x/config.json", {"PATH": "/bin", "AWS_SECRET_ACCESS_KEY": "s", "NUXIVA_SECRET_KEY": "k"})
        self.assertEqual(env, {"PATH": "/bin", "NUXIVA_APP_BRIDGE_CONFIG": "/x/config.json"})

    def test_default_binary_per_platform(self):
        self.assertEqual(default_binary("/opt/x"), "/opt/x")
        with mock.patch("os.name", "nt"):
            self.assertTrue(default_binary("").endswith("nuxiva-app-bridge.exe"))

    def test_manifest(self):
        manifest = AppBridgeTool().manifest
        self.assertEqual(manifest.id, "app_bridge")
        self.assertIn("unity", manifest.parameters["properties"]["app"]["enum"])

    def test_missing_config_is_reported(self):
        with mock.patch.object(settings, "NUXIVA_APP_BRIDGE_CONFIG", "/nonexistent/app_bridge.json"):
            result = asyncio.run(run_app_bridge("godot", {"grant": "g", "path": "p"}, {"op": "probe"}))
        self.assertEqual(result["status"], "error")
        self.assertEqual(result["reason"], "app.config_missing")


@unittest.skipUnless(BINARY.is_file() and os.access(BINARY, os.X_OK), "nuxiva-app-bridge not built")
class NativeBridgeTest(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp(prefix="nuxiva-bridge-"))
        (self.tmp / "work").mkdir()
        self.config = self.tmp / "app_bridge.json"
        self.config.write_text(json.dumps({"grants": [{"alias": "cad", "root": str(self.tmp / "work"), "access": "read_write"}]}))

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def run_tool(self, op, mode):
        with mock.patch.object(settings, "NUXIVA_APP_BRIDGE_BIN", str(BINARY)), mock.patch.object(settings, "NUXIVA_APP_BRIDGE_CONFIG", str(self.config)):
            return asyncio.run(run_app_bridge("autocad", {"grant": "cad", "path": "casa"}, op, mode))

    def test_plan_then_run_writes_dxf(self):
        op = {"op": "drawing", "path": "pianta.dxf", "drawing": DRAWING}
        planned = self.run_tool(op, "plan")
        self.assertEqual(planned["status"], "success")
        self.assertFalse((self.tmp / "work" / "casa").exists())
        ran = self.run_tool(op, "run")
        self.assertEqual(ran["status"], "success")
        self.assertTrue(ran["performed"])
        self.assertIn("LINE", (self.tmp / "work" / "casa" / "pianta.dxf").read_text())

    def test_traversal_is_refused_by_native_layer(self):
        result = self.run_tool({"op": "drawing", "path": "../../fuori.dxf", "drawing": DRAWING}, "run")
        self.assertEqual(result["status"], "error")
        self.assertEqual(result["reason"], "app.error.invalid.path.component")


if __name__ == "__main__":
    unittest.main()
