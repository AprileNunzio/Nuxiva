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


class StepFormatTest(unittest.TestCase):
    def test_step_uses_its_own_engine_and_extension(self):
        engine = mock.Mock(side_effect=fake_engine)
        with mock.patch("native_module.feature", return_value=engine) as feature:
            export3mf.build(fallback.prepare(SPEC), 100.0, False, "step")
        feature.assert_called_once_with("holo_export_step")

    def test_unknown_format_is_refused(self):
        with mock.patch("native_module.feature", return_value=mock.Mock()):
            with self.assertRaises(ValueError):
                export3mf.build(fallback.prepare(SPEC), 100.0, False, "obj")

    def test_step_file_is_saved_with_its_extension(self):
        with tempfile.TemporaryDirectory() as tmp:
            from agenti.shares import archive
            with mock.patch.object(archive, "ROOT", Path(tmp)), mock.patch.dict("os.environ", {"NUXIVA_SHARES": "1"}):
                saved = export3mf.save(b"ISO-10303-21;", "Casco", "step")
            self.assertTrue(saved.name.endswith("Casco.step"))


class StoreTest(unittest.TestCase):
    def test_file_goes_to_the_share_folder_with_a_dated_unique_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            from agenti.shares import archive
            with mock.patch.object(archive, "ROOT", Path(tmp)), mock.patch.dict("os.environ", {"NUXIVA_SHARES": "1"}):
                first = export3mf.save(b"PK", "Casco / v1")
                second = export3mf.save(b"PK", "Casco / v1")
            self.assertEqual(first.parent.name, "03 Modelli 3D")
            self.assertTrue(first.name.endswith("Casco-v1.3mf"))
            self.assertNotEqual(first, second)
            self.assertEqual(first.read_bytes(), b"PK")

    def test_without_shares_it_stays_private_on_the_server(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch("config.STATE_DIR", Path(tmp)), mock.patch.dict("os.environ", {"NUXIVA_SHARES": "0"}):
            path = export3mf.save(b"PK", "x")
            self.assertEqual(path.parent.name, "prototipi")
            self.assertEqual(path.parent.stat().st_mode & 0o777, 0o700)


class ToolTest(unittest.TestCase):
    def run_tool(self, scene, *args):
        fake = Session()
        if scene:
            fake.begin("blocco")
            fake.scene_ready(fake.data["id"], scene, "designed")
        from agenti.shares import archive
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(archive, "ROOT", Path(tmp)), mock.patch.dict("os.environ", {"NUXIVA_SHARES": "1"}), \
                mock.patch.object(export_tool, "session", fake), mock.patch("native_module.feature", return_value=fake_engine):
            return asyncio.run(export_tool.holo_export_3mf(*args))

    def test_tool_saves_the_file_and_demands_human_confirmation_for_printing(self):
        out = json.loads(self.run_tool(fallback.prepare(SPEC), "100"))
        self.assertEqual(out["print"], "needs_human_confirmation")
        self.assertTrue(out["file"].endswith(".3mf"))
        self.assertEqual(out["folder"], "03 Modelli 3D")

    def test_step_tool_saves_a_step_file_without_print_flag(self):
        fake = Session()
        fake.begin("blocco")
        fake.scene_ready(fake.data["id"], fallback.prepare(SPEC), "designed")
        from agenti.shares import archive
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(archive, "ROOT", Path(tmp)), mock.patch.dict("os.environ", {"NUXIVA_SHARES": "1"}), \
                mock.patch.object(export_tool, "session", fake), mock.patch("native_module.feature", return_value=fake_engine):
            out = json.loads(asyncio.run(export_tool.holo_export_step("100")))
        self.assertTrue(out["file"].endswith(".step"))
        self.assertNotIn("print", out)

    def test_tool_reports_problems_as_text(self):
        scene = fallback.prepare(SPEC)
        self.assertEqual(self.run_tool(None, "100"), "ERRORE holo_no_scene")
        self.assertEqual(self.run_tool(scene, "abc"), "ERRORE holo_bad_model")
        self.assertEqual(self.run_tool(scene, "0"), "ERRORE holo_bad_model")


if __name__ == "__main__":
    unittest.main()
