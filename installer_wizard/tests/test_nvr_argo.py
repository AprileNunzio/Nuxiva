import json
import os
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.nvr import argo

FAKE = """#!/bin/sh
case "$1" in
  settings-show) echo '{"mode":"balanced","language":"it","biometrics":false}' ;;
  settings-set) cat > "$ARGO_TEST_IN"; echo '{"mode":"saver"}' ;;
  events) echo '{"events":[{"id":"a"}]}' ;;
  search) cat > "$ARGO_TEST_IN"; echo '{"hits":[{"event":{"id":"a","label":"person","camera":"c1","start_ms":1},"score":100}]}' ;;
  publish-plan) echo '{"messages":[{"topic":"nuxiva/nvr/c1/event/person","payload":"on","retain":false},{"bad":1}]}' ;;
  *) exit 2 ;;
esac
"""


class PatchTest(unittest.TestCase):
    def test_accepts_known_fields(self):
        self.assertEqual(argo.clean_patch({"mode": "saver", "biometrics": True}), {"mode": "saver", "biometrics": True})

    def test_rejects_unknown_or_bad_values(self):
        for body in ({"mode": "turbo"}, {"language": "xx"}, {"biometrics": "yes"}, {"extra": 1}, [], "x", None):
            with self.assertRaises(argo.ArgoError):
                argo.clean_patch(body)


class BinaryTest(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.bin = Path(self.dir.name) / "nuxiva-argo"
        self.bin.write_text(FAKE)
        self.bin.chmod(self.bin.stat().st_mode | stat.S_IXUSR)
        self.input = Path(self.dir.name) / "in.json"
        env = mock.patch.dict(os.environ, {"ARGO_TEST_IN": str(self.input)})
        env.start()
        self.addCleanup(env.stop)
        for patch in (mock.patch.object(argo, "NATIVE", str(self.bin)), mock.patch.object(argo, "STATE", Path(self.dir.name))):
            patch.start()
            self.addCleanup(patch.stop)

    def test_get_and_set(self):
        self.assertEqual(argo.get_settings()["mode"], "balanced")
        self.assertEqual(argo.set_settings({"mode": "saver"})["mode"], "saver")
        self.assertEqual(json.loads(self.input.read_text()), {"mode": "saver"})

    def test_invalid_patch_never_reaches_binary(self):
        with self.assertRaises(argo.ArgoError):
            argo.set_settings({"mode": "turbo"})
        self.assertFalse(self.input.exists())

    def test_events_and_search(self):
        self.assertEqual(argo.list_events(5), [{"id": "a"}])
        hits = argo.search("persona ieri", 5)
        self.assertEqual(hits[0]["event"]["label"], "person")
        self.assertEqual(json.loads(self.input.read_text())["text"], "persona ieri")

    def test_search_validation(self):
        for text, limit in (("", 5), ("x" * 300, 5), (None, 5), ("ok", 0), ("ok", 999), ("ok", True)):
            with self.assertRaises(argo.ArgoError):
                argo.search(text, limit)
        with self.assertRaises(argo.ArgoError):
            argo.list_events(0)

    def test_publish_plan_filters_malformed_messages(self):
        from agenti.nvr import argo_publish
        self.assertEqual([m["topic"] for m in argo_publish.plan(0)], ["nuxiva/nvr/c1/event/person"])

    def test_missing_binary_is_unavailable(self):
        with mock.patch.object(argo, "NATIVE", str(Path(self.dir.name) / "none")):
            with self.assertRaises(argo.ArgoError) as ctx:
                argo.get_settings()
        self.assertEqual(ctx.exception.status, 503)

    def test_status_reports_stale_as_not_running(self):
        self.assertFalse(argo.status()["running"])
        (Path(self.dir.name) / "status.json").write_text(json.dumps({"updated_ms": 1, "profile": None, "events": {}}))
        self.assertFalse(argo.status()["running"])
        import time
        (Path(self.dir.name) / "status.json").write_text(json.dumps({"updated_ms": time.time() * 1000, "profile": {}, "events": {"c": 2}}))
        out = argo.status()
        self.assertTrue(out["running"])
        self.assertEqual(out["events"], {"c": 2})


if __name__ == "__main__":
    unittest.main()


class ArgoLiveNames(unittest.TestCase):
    def test_only_safe_names_are_accepted(self):
        try:
            from agenti.nvr import argo_live
        except ImportError:
            self.skipTest("fastapi")
        self.assertTrue(argo_live.FILE.fullmatch("index.m3u8"))
        self.assertTrue(argo_live.FILE.fullmatch("s00012.ts"))
        for bad in ("../index.m3u8", "s1.ts", "index.m3u8/", "a.sh", "s00012.ts\n"):
            self.assertIsNone(argo_live.FILE.fullmatch(bad), bad)
        self.assertIsNone(argo_live.CAMERA.fullmatch("../x"))
        self.assertTrue(argo_live.CAMERA.fullmatch("cam_1-a"))


class ArgoTelegram(unittest.TestCase):
    def test_patch_accepts_only_wellformed_values(self):
        token = "123456789:AAH-abcdefghijklmnopqrstuvwxyz012345"
        self.assertEqual(argo.clean_patch({"telegram_token": token, "telegram_chat": "-1001", "telegram_enabled": True})["telegram_chat"], "-1001")
        self.assertEqual(argo.clean_patch({"telegram_token": ""}), {"telegram_token": ""})
        for bad in ({"telegram_token": "x"}, {"telegram_chat": "1;2"}, {"telegram_enabled": "yes"}, {"telegram_chat": 5}):
            with self.assertRaises(argo.ArgoError):
                argo.clean_patch(bad)

    def test_plan_rejects_malformed_secret_from_binary(self):
        from agenti.nvr import argo_telegram
        with mock.patch.object(argo, "_run", return_value={"enabled": True, "token": "../x", "chat": "1", "texts": ["a"]}):
            self.assertFalse(argo_telegram.plan(0)["enabled"])
        good = {"enabled": True, "token": "123456789:AAH-abcdefghijklmnopqrstuvwxyz012345", "chat": "7", "texts": ["Persona su cam", 5, "x" * 300]}
        with mock.patch.object(argo, "_run", return_value=good):
            self.assertEqual(argo_telegram.plan(0)["texts"], ["Persona su cam"])
