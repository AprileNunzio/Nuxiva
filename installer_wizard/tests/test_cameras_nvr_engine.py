import asyncio
import json
import stat
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import nvr_engine
from agenti.cameras import tools_nvr


class Rec:
    def __init__(self, items):
        self.items = items

    @staticmethod
    def _recording(c):
        return bool(c.get("enabled") and c.get("record") and c.get("consent"))


def cam(cid, kind="rtsp", url="rtsp://u:p@192.168.1.5/live", record=True):
    return {"id": cid, "name": cid, "kind": kind, "url": url, "enabled": True, "record": record, "consent": True, "retention_min": 15}


class EngineTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        root = Path(self.tmp.name)
        self.patches = [
            mock.patch.object(nvr_engine, "ROOT", root),
            mock.patch.object(nvr_engine, "CONFIG", root / "config.json"),
            mock.patch.object(nvr_engine, "STATUS", root / "status.json"),
            mock.patch.object(nvr_engine, "hardware", return_value={"plan": {"storage_free_mb": 1000, "ai": "light", "max_record_streams": 8, "max_live_streams": 4}}),
        ]
        for p in self.patches:
            p.start()
        self.addCleanup(lambda: [p.stop() for p in self.patches])
        self.addCleanup(self.tmp.cleanup)

    def test_config_has_only_recording_network_cameras_and_is_private(self):
        items = {"a": cam("a"), "b": cam("b", kind="webcam", url="0"), "c": cam("c", record=False)}
        with mock.patch.object(nvr_engine, "cameras", Rec(items)):
            config = nvr_engine.write_config()
        self.assertEqual([c["camera"] for c in config["cameras"]], ["a"])
        self.assertEqual(stat.S_IMODE(nvr_engine.CONFIG.stat().st_mode), 0o600)
        self.assertEqual(json.loads(nvr_engine.CONFIG.read_text())["segment_s"], 60)
        self.assertEqual(config["quota_bytes"], 1000 * 1024 * 1024 // 2)

    def test_status_requires_fresh_file(self):
        self.assertFalse(nvr_engine.status()["running"])
        nvr_engine.STATUS.write_text(json.dumps({"updated_ms": time.time() * 1000, "cameras": {"a": {"state": "recording"}}}))
        self.assertTrue(nvr_engine.status()["running"])
        nvr_engine.STATUS.write_text(json.dumps({"updated_ms": 1, "cameras": {}}))
        self.assertFalse(nvr_engine.status()["running"])

    def test_disabled_by_default(self):
        with mock.patch.dict("os.environ", {}, clear=False):
            self.assertFalse(nvr_engine.enabled())


class ToolTests(unittest.TestCase):
    def run_tool(self, coro):
        return asyncio.run(coro)

    def test_status_text(self):
        overview = {"engine": "legacy", "running": False, "hardware": {"plan": {"ai": "light", "max_record_streams": 8, "max_live_streams": 4, "storage_free_mb": 20480}},
                    "cameras": [{"id": "a", "name": "Ingresso", "recording": True, "engine": "idle"}]}
        with mock.patch.object(nvr_engine, "overview", return_value=overview):
            text = self.run_tool(tools_nvr.nvr_status())
        self.assertIn("registratore integrato", text)
        self.assertIn("Ingresso: registra", text)
        self.assertIn("20 GB", text)

    def test_retention_rejects_odd_values(self):
        with mock.patch.object(tools_nvr, "registered", return_value={"id": "a", "name": "Ingresso"}):
            with self.assertRaises(ValueError):
                self.run_tool(tools_nvr.camera_retention("Ingresso", 7))

    def test_ptz_rejects_unknown_action_and_reports_failure(self):
        with mock.patch.object(tools_nvr, "registered", return_value={"id": "a", "name": "Ingresso"}):
            with self.assertRaises(ValueError):
                self.run_tool(tools_nvr.camera_ptz("Ingresso", "salta"))
            with mock.patch.object(tools_nvr.ptz, "move", return_value={"ok": False, "error": "ptz_failed"}):
                with self.assertRaises(ValueError):
                    self.run_tool(tools_nvr.camera_ptz("Ingresso", "su"))
            with mock.patch.object(tools_nvr.ptz, "move", return_value={"ok": True}) as move:
                self.assertIn("eseguito", self.run_tool(tools_nvr.camera_ptz("Ingresso", "sinistra")))
                self.assertEqual(move.call_args.args, ("a", -1.0, 0.0, 0.0))


if __name__ == "__main__":
    unittest.main()


class StoreTests(unittest.TestCase):
    def test_key_is_private_and_segments_listed(self):
        from agenti.cameras import nvr_store
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with mock.patch.object(nvr_engine, "ROOT", root):
                key = nvr_engine.ensure_key()
                self.assertEqual(stat.S_IMODE(key.stat().st_mode), 0o600)
                self.assertEqual(len(key.read_bytes()), 32)
                self.assertEqual(nvr_engine.ensure_key().read_bytes(), key.read_bytes())
                folder = root / "segments" / "cam1"
                folder.mkdir(parents=True)
                (folder / "20260101-000000.nvx").write_bytes(b"x")
                self.assertEqual([r["id"] for r in nvr_store.segments("cam1")], ["20260101-000000"])
                self.assertEqual(nvr_store.segments("../x"), [])
                self.assertIsNone(nvr_store.open_segment("cam1", "../etc"))


class MaskTests(unittest.TestCase):
    def test_masks_are_validated_and_scaled(self):
        from agenti.cameras import options
        self.assertEqual(options.masks_of([[0.1, 0.2, 0.3, 0.4]], []), [[0.1, 0.2, 0.3, 0.4]])
        self.assertEqual(options.masks_of([[0.9, 0, 0.5, 0.1]], []), [])
        self.assertEqual(options.masks_of([[0, 0, 0, 0.1]], []), [])
        self.assertEqual(options.masks_of("x", []), [])
        with mock.patch.object(options, "get", return_value={"privacy_masks": [[0.1, 0.2, 0.3, 0.4]]}):
            self.assertEqual(nvr_engine.masks_for("abc"), [[100, 200, 300, 400]])
