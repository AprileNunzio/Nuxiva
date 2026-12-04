import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import eng_service
from agenti.pcb.tools import pcb_tools

REQUEST = {"title": "Luce", "board": {"width_mm": 30, "height_mm": 20}, "parts": []}


def fake_engine(raw):
    return "(kicad_pcb (version 20221018))\n", json.dumps({"title": "Luce", "parts": 1})


class ExportTest(unittest.TestCase):
    def run_tool(self, engine, request=REQUEST):
        from agenti.shares import archive
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(archive, "ROOT", Path(tmp)), \
                mock.patch.dict("os.environ", {"NUXIVA_SHARES": "1"}), mock.patch("native_module.feature", return_value=engine):
            result = asyncio.run(pcb_tools.pcb_export(json.dumps(request)))
            saved = [p for p in Path(tmp).rglob("*.kicad_pcb")]
            return result, saved, [p.read_text() for p in saved]

    def test_file_is_saved_in_the_projects_folder(self):
        result, saved, texts = self.run_tool(fake_engine)
        out = json.loads(result)
        self.assertTrue(out["file"].endswith("Luce.kicad_pcb"))
        self.assertEqual(out["folder"], "09 Progetti")
        self.assertEqual(len(saved), 1)
        self.assertTrue(texts[0].startswith("(kicad_pcb"))

    def test_missing_engine_is_reported_as_text(self):
        result, saved, _ = self.run_tool(None)
        self.assertEqual(result, "ERRORE eng_native_missing")
        self.assertEqual(saved, [])

    def test_engine_refusal_is_reported_as_text(self):
        def refuse(raw):
            raise ValueError("eng_bad_ref")

        result, saved, _ = self.run_tool(refuse)
        self.assertEqual(result, "ERRORE eng_bad_ref")
        self.assertEqual(saved, [])

    def test_oversized_request_is_refused_before_the_engine(self):
        engine = mock.Mock()
        with mock.patch("native_module.feature", return_value=engine):
            with self.assertRaises(ValueError):
                eng_service.export_kicad("x" * 70_000)
        engine.assert_not_called()


if __name__ == "__main__":
    unittest.main()
