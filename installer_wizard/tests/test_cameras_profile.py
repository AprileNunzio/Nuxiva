import json
import stat
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import events, nvr_engine, options


class ProfileOptionTests(unittest.TestCase):
    def test_modes_buffers_and_detectors_are_validated(self):
        value = options.validate({"record_mode": "x", "buffer_min": 5, "detectors": ["fall", "bogus", "cry"], "audio_transcript": False})
        self.assertEqual(value["record_mode"], "events")
        self.assertEqual(value["buffer_min"], 15)
        self.assertEqual(value["detectors"], [d for d in options.DETECTORS if d in ("fall", "cry")])
        self.assertFalse(value["audio_transcript"])
        self.assertEqual(options.validate({"record_mode": "continuous"})["record_mode"], "continuous")

    def test_disabled_detector_drops_event(self):
        sid = "c-aaaaaaaa"
        with mock.patch.object(options, "get", return_value={**options.DEFAULTS, "detectors": ["fall"]}):
            self.assertTrue(events.enabled("fall", sid))
            self.assertFalse(events.enabled("cry", sid))
            self.assertTrue(events.enabled("offline", sid))
            before = len(events.items)
            events.add("cry", sid, "X", "pianto")
            self.assertEqual(len(events.items), before)


class EngineProfileTests(unittest.TestCase):
    def test_event_log_is_private_and_bounded(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with mock.patch.object(nvr_engine, "ROOT", root):
                for _ in range(3):
                    nvr_engine.note_event({"source": "c-abcdef12", "at": 1_900_000_000.0})
                nvr_engine.note_event({"source": "w-abcdef12", "at": 1.0})
                path = root / "events.json"
                self.assertEqual(stat.S_IMODE(path.stat().st_mode), 0o600)
                data = json.loads(path.read_text())
                self.assertEqual(list(data), ["abcdef12"])

    def test_retention_depends_on_mode(self):
        cam = {"id": "abcdef12", "retention_min": 1440}
        with mock.patch.object(options, "get", return_value={**options.DEFAULTS, "record_mode": "continuous"}):
            self.assertEqual(nvr_engine.continuous_ms(cam), 1440 * 60_000)
        with mock.patch.object(options, "get", return_value={**options.DEFAULTS, "record_mode": "events", "buffer_min": 60}):
            self.assertEqual(nvr_engine.continuous_ms(cam), 60 * 60_000)


class ProfileViewTests(unittest.TestCase):
    def test_read_and_write_route_each_part_to_its_store(self):
        from agenti.cameras import profile
        row = {"id": "c-abcdef12", "name": "Ingresso", "kind": "ip", "main": False, "ir": False, "node": "", "stream": True, "hidden": False}
        cam = {"id": "abcdef12", "name": "Ingresso", "kind": "rtsp", "enabled": True, "record": True, "consent": True, "retention_min": 60}
        with mock.patch.object(profile.live, "find", return_value=row), \
                mock.patch.object(profile.unified, "registry_of", return_value=cam), \
                mock.patch.object(profile, "audio_state", return_value={"available": True, "record": False, "allowed": False, "private": False, "reason": ""}), \
                mock.patch.object(profile.options, "put") as put, \
                mock.patch.object(profile.unified, "set_record") as set_record, \
                mock.patch.object(profile, "set_audio") as set_audio:
            view = profile.read("c-abcdef12")
            self.assertEqual(view["record"]["retention_min"], 60)
            self.assertIn("events", view["choices"]["modes"])
            profile.write("c-abcdef12", {"options": {"record_mode": "continuous", "evil": 1}, "record": {"retention_min": 1440}, "audio": {"record": True}})
        put.assert_called_once_with("c-abcdef12", {"record_mode": "continuous"})
        set_record.assert_called_once()
        set_audio.assert_called_once_with(cam, True)


class ConfigToolTests(unittest.TestCase):
    def test_config_maps_words_to_options(self):
        import asyncio
        from agenti.cameras import tools_nvr
        row = {"id": "c-abcdef12", "name": "Ingresso", "kind": "ip"}
        with mock.patch.object(tools_nvr, "pick", return_value=row), mock.patch.object(tools_nvr.live, "listing", return_value=[row]), \
                mock.patch("agenti.cameras.profile.write") as write, \
                mock.patch.object(tools_nvr.options, "get", return_value={**options.DEFAULTS, "detectors": ["fall", "cry"]}):
            asyncio.run(tools_nvr.camera_config("ingresso", "modalita", "continua"))
            asyncio.run(tools_nvr.camera_config("ingresso", "trascrizione_video", "no"))
            asyncio.run(tools_nvr.camera_config("ingresso", "rilevatore_cry", "false"))
            asyncio.run(tools_nvr.camera_config("ingresso", "audio", "si"))
            with self.assertRaises(ValueError):
                asyncio.run(tools_nvr.camera_config("ingresso", "inventata", "1"))
            with self.assertRaises(ValueError):
                asyncio.run(tools_nvr.camera_config("ingresso", "modalita", "boh"))
        bodies = [c.args[1] for c in write.call_args_list]
        self.assertEqual(bodies[0], {"options": {"record_mode": "continuous"}})
        self.assertEqual(bodies[1], {"options": {"diary": False}})
        self.assertEqual(bodies[2], {"options": {"detectors": ["fall"]}})
        self.assertEqual(bodies[3], {"audio": {"record": True}})
