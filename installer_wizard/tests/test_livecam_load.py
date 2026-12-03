import asyncio
import time
import unittest
from unittest import mock

from agenti.cameras import live, presets
from agenti.cameras.cameras import Cameras, cameras
from agenti.voicestudio import idle_guard

MAIN = "rtsp://10.0.0.5:554/Streaming/Channels/101"
SUB = "rtsp://10.0.0.5:554/Streaming/Channels/102"


def source(**extra) -> dict:
    return {"id": "c-abcdef12", "name": "Ingresso", "kind": "ip", "device": MAIN, "main": False, "stream": True, **extra}


class TestLiveCamLoad(unittest.TestCase):
    def setUp(self):
        live._preview_failed.clear()

    def test_configured_width_is_respected(self):
        commands = []

        async def snap(source_id, command, feed=None):
            commands.append(command)
            return b"\xff\xd8\xff\xd9"

        with mock.patch.object(live, "settings", return_value=(5, 640, 4)), \
                mock.patch.object(live.capture, "snapshot", side_effect=snap), \
                mock.patch.object(live.shutil, "which", return_value="/usr/bin/ffmpeg"):
            asyncio.run(live.snapshot_bytes(source()))
        self.assertTrue(any("scale=640:-2" in part for part in commands[0]))
        self.assertFalse(any("1280" in part for part in commands[0]))

    def test_secondary_stream_first_then_main(self):
        self.assertEqual([c["device"] for c in live.candidates(source())], [SUB, MAIN])
        explicit = "rtsp://10.0.0.5:554/low"
        self.assertEqual([c["device"] for c in live.candidates(source(preview=explicit))], [explicit, SUB, MAIN])
        self.assertEqual(presets.sub_stream("rtsp://10.0.0.5:7447/token"), "")

    def test_failed_derived_stream_falls_back_and_is_remembered(self):
        tried = []

        async def snap(source_id, command, feed=None):
            tried.append(next(p for p in command if p.startswith("rtsp://")))
            return b"" if tried[-1] == SUB else b"\xff\xd8\xff\xd9"

        with mock.patch.object(live, "settings", return_value=(5, 640, 4)), \
                mock.patch.object(live.capture, "snapshot", side_effect=snap), \
                mock.patch.object(live.shutil, "which", return_value="/usr/bin/ffmpeg"):
            self.assertTrue(asyncio.run(live.snapshot_bytes(source())))
            asyncio.run(live.snapshot_bytes(source()))
        self.assertEqual(tried, [SUB, MAIN, MAIN])


class TestPreviewUrlField(unittest.TestCase):
    def test_preview_url_is_validated_and_never_listed(self):
        cam = cameras._validate({"name": "Cortile", "kind": "rtsp", "url": MAIN, "preview_url": SUB}, {})
        self.assertEqual(cam["preview_url"], SUB)
        safe = Cameras._safe({"id": "x", **cam})
        self.assertNotIn("preview_url", safe)
        self.assertTrue(safe["has_preview"])
        with self.assertRaises(ValueError):
            cameras._validate({"name": "Cortile", "kind": "rtsps", "url": "rtsps://10.0.0.5/a", "preview_url": SUB}, {})


class TestVoiceStudioIdleGuard(unittest.TestCase):
    def setUp(self):
        idle_guard.state.update(in_flight=0, last=time.time() - 3600, hot_since=0.0, checked=0.0)
        patcher = mock.patch.object(idle_guard, "local_container", return_value=True)
        patcher.start()
        self.addCleanup(patcher.stop)

    def run_tick(self, cpu: str, calls: list, reports: list) -> bool:
        async def sh(*cmd, timeout=60):
            calls.append(cmd[:2])
            return 0, cpu

        idle_guard.state["checked"] = 0.0
        return asyncio.run(idle_guard.tick(sh, lambda c, m: reports.append((c, m))))

    def test_restart_only_after_sustained_idle_load(self):
        calls, reports = [], []
        self.assertFalse(self.run_tick("512.40%", calls, reports))
        idle_guard.state["hot_since"] -= 3600
        self.assertTrue(self.run_tick("498.00%", calls, reports))
        self.assertIn(("docker", "restart"), calls)
        self.assertEqual(reports[0][0], 498)

    def test_quiet_or_busy_container_is_left_alone(self):
        calls, reports = [], []
        self.assertFalse(self.run_tick("0.20%", calls, reports))
        idle_guard.begin()
        self.assertFalse(self.run_tick("600%", calls, reports))
        idle_guard.end()
        self.assertNotIn(("docker", "restart"), calls)


if __name__ == "__main__":
    unittest.main()
