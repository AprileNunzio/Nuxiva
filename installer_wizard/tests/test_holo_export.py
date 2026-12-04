import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.hands.holo import export3mf, export_tool, fallback
from agenti.hands.holo.session import Session

SPEC = {"title": "Prova", "parts": [{"name": "blocco", "shape": "box", "size": [4, 2, 2], "position": [0, 0, 0]}]}


def fake_engine(scene, extent, include):
    return b"PK\x03\x04data", json.dumps({"printable": True, "parts_exported": 1, "size_mm": [extent, 1, 1]})


class BuildTest(unittest.TestCase):
    def test_engine_receives_compact_scene_and_options(self):
        engine = mock.Mock(side_effect=fake_engine)
        with mock.patch("native_module.feature", return_value=engine):
            data, report = export3mf.build(fallback.prepare(SPEC), 120.0, True)
        self.assertTrue(data.startswith(b"PK"))
        self.assertEqual(report["size_mm"][0], 120.0)
        self.assertEqual(engine.call_args.args[1:], (120.0, True))

    def test_missing_engine_and_bad_values_fail_loudly(self):
        scene = fallback.prepare(SPEC)
        with mock.patch("native_module.feature", return_value=None):
            with self.assertRaises(RuntimeError):
                export3mf.build(scene, 100.0)
        with mock.patch("native_module.feature", return_value=mock.Mock()):
            for extent in (0, -1, 5000, float("nan")):
                with self.assertRaises(ValueError):
                    export3mf.build(scene, extent)
            with self.assertRaises(ValueError):
                export3mf.build([], 10)


class StoreTest(unittest.TestCase):
    def test_files_are_private_and_ids_are_validated(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch("config.STATE_DIR", Path(tmp)):
            ident, path = export3mf.save(b"PK")
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertEqual(export3mf.path_of(ident), path)
            for bad in ("../x", "A" * 8, "", "abc"):
                with self.assertRaises(ValueError):
                    export3mf.path_of(bad)
            with self.assertRaises(LookupError):
                export3mf.path_of("deadbeef12345678")


class ToolTest(unittest.TestCase):
    def run_tool(self, scene, *args):
        fake = Session()
        if scene:
            fake.begin("blocco")
            fake.scene_ready(fake.data["id"], scene, "designed")
        with tempfile.TemporaryDirectory() as tmp, mock.patch("config.STATE_DIR", Path(tmp)), mock.patch.object(export_tool, "session", fake), \
                mock.patch("native_module.feature", return_value=fake_engine):
            return asyncio.run(export_tool.holo_export_3mf(*args))

    def test_tool_saves_the_file_and_demands_human_confirmation_for_printing(self):
        out = json.loads(self.run_tool(fallback.prepare(SPEC), "100"))
        self.assertEqual(out["print"], "needs_human_confirmation")
        self.assertTrue(out["file_id"])

    def test_tool_reports_problems_as_text(self):
        scene = fallback.prepare(SPEC)
        self.assertEqual(self.run_tool(None, "100"), "ERRORE holo_no_scene")
        self.assertEqual(self.run_tool(scene, "abc"), "ERRORE holo_bad_model")
        self.assertEqual(self.run_tool(scene, "0"), "ERRORE holo_bad_model")


if __name__ == "__main__":
    unittest.main()
