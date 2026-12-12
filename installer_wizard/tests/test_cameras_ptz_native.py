import json
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import ptz_native
from agenti.cameras.ptz import ptz

CAM = {"id": "abc", "name": "Ingresso", "kind": "onvif", "url": "rtsp://us%40er:p%3Aw@192.168.1.5:554/live"}


def script(directory: str, reply: dict) -> Path:
    path = Path(directory) / "nuxiva-cam-ptz"
    log = Path(directory) / "input.json"
    path.write_text(f"#!/bin/sh\ncat > '{log}'\necho '{json.dumps(reply)}'\n")
    path.chmod(path.stat().st_mode | stat.S_IXUSR)
    return path


class NativePtzTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def patch(self, reply):
        binary = script(self.tmp.name, reply)
        p = mock.patch.object(ptz_native, "BIN", binary)
        p.start()
        self.addCleanup(p.stop)
        return Path(self.tmp.name) / "input.json"

    def test_credentials_decoded_and_sent_on_stdin_only(self):
        log = self.patch({"ok": True, "presets": [], "token": ""})
        result = ptz_native.run(CAM, {"op": "stop"})
        self.assertTrue(result["ok"])
        sent = json.loads(log.read_text())
        self.assertEqual((sent["access"]["user"], sent["access"]["password"], sent["access"]["host"]), ("us@er", "p:w", "192.168.1.5"))

    def test_errors_are_mapped(self):
        self.patch({"ok": False, "error": "cam.auth.failed"})
        self.assertEqual(ptz_native.run(CAM, {"op": "stop"}), {"ok": False, "error": "ptz_auth_failed"})

    def test_public_or_loopback_urls_never_reach_binary(self):
        self.patch({"ok": True})
        for url in ("rtsp://8.8.8.8/x", "rtsp://127.0.0.1/x", "rtsp://169.254.1.1/x"):
            self.assertEqual(ptz_native.run({**CAM, "url": url}, {"op": "stop"})["error"], "ptz_unavailable")

    def test_resolve_preset_by_name(self):
        self.patch({"ok": True, "presets": [{"token": "7", "name": "Porta"}]})
        self.assertEqual(ptz_native.resolve_preset(CAM, "porta"), "7")
        self.assertEqual(ptz_native.resolve_preset(CAM, "sconosciuta"), "")

    def test_controller_uses_native_for_goto_and_move(self):
        self.patch({"ok": True, "presets": [{"token": "7", "name": "Porta"}]})
        with mock.patch.object(ptz, "get_camera", return_value=CAM):
            self.assertTrue(ptz.goto_preset("abc", "Porta")["ok"])
            self.assertEqual(ptz.goto_preset("abc", "Altra")["error"], "preset_unknown")
            self.assertTrue(ptz.move("abc", 0.5, 0.0)["ok"])


if __name__ == "__main__":
    unittest.main()
