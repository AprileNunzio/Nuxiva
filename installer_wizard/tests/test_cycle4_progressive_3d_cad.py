import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.agency import cad_pipeline, commands, presence, service, tools, workspace
from agenti.hands.holo.session import session as holo_session


SAMPLE_SCENE = {
    "title": "Motore 4 Cilindri in Linea",
    "source": "model",
    "layers": 3,
    "parts": [
        {"name": "monoblocco", "label": "Monoblocco", "info": "Struttura principale in alluminio che ospita i cilindri.",
         "group": "Blocco motore", "shape": "box", "size": [38, 28, 22], "at": [0, 14, 0], "rot": [0, 0, 0],
         "color": "#7b8794", "metal": 0.85, "rough": 0.32, "layer": 0},
        {"name": "albero_motore", "label": "Albero motore", "info": "Trasforma il moto alternato dei pistoni in rotazione.",
         "group": "Manovellismo", "shape": "cylinder", "r": 2.4, "h": 36, "at": [0, 6, 0], "rot": [0, 0, 90],
         "color": "#cbd5e1", "metal": 0.95, "rough": 0.2, "layer": 2},
        {"name": "pistone_1", "label": "Pistone 1", "info": "Comprime la miscela aria-carburante nel cilindro 1.",
         "group": "Manovellismo", "shape": "cylinder", "r": 3.8, "h": 7, "at": [-12, 18, 0], "rot": [0, 0, 0],
         "color": "#e2e8f0", "metal": 0.9, "rough": 0.25, "layer": 2},
    ],
}


class Cycle4CadPipelineTest(unittest.TestCase):
    def test_blender_script_is_valid_python_and_contains_pbr_and_bevel(self):
        script = cad_pipeline.generate_blender_script(SAMPLE_SCENE, "/tmp/a.glb", "/tmp/a.stl", "/tmp/a.obj", detail_level=3)
        compile(script, "blender_cad.py", "exec")
        self.assertIn("Principled BSDF", script)
        self.assertIn("BEVEL", script)
        self.assertIn("export_scene.gltf", script)
        self.assertIn("Blocco motore", script)
        self.assertIn("Manovellismo", script)

    def test_build_progressive_and_refine_update_files_and_live_hologram(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "09 Progetti"
            (base / "motore-v4").mkdir(parents=True)
            fake_blobs = {"glb": b"glTF" + b"\x00" * 200, "stl": b"solid " + b"\x00" * 160, "obj": b"o part\n", "mtl": b"newmtl m0\n"}
            with mock.patch.object(workspace, "root", return_value=base), \
                 mock.patch.object(cad_pipeline, "_design_scene", new=mock.AsyncMock(return_value=("Motore 4 Cilindri", SAMPLE_SCENE))), \
                 mock.patch.object(cad_pipeline, "run_blender", new=mock.AsyncMock(return_value=(True, fake_blobs, ""))):
                manifest = asyncio.run(cad_pipeline.build_progressive("motore-v4", "motore 4 cilindri", detail_level=2, live=True))
                self.assertEqual(manifest["engine"], "blender")
                self.assertEqual(manifest["stage"], 2)
                self.assertTrue((base / "motore-v4" / "cad" / "scene.json").is_file())
                self.assertTrue((base / "motore-v4" / "cad" / "motore-4-cilindri.glb").is_file())
                self.assertTrue((base / "motore-v4" / "cad" / "motore-4-cilindri_blender.py").is_file())
                self.assertTrue(holo_session.active())
                self.assertEqual(holo_session.snapshot()["subject"], "Motore 4 Cilindri")

                ctx = tools.Context(project_id="p-eng", folder="motore-v4")
                refined = asyncio.run(tools.call(ctx, "refine_3d_cad", {"directory": "cad", "detail_level": 3}))
                self.assertIn("refined 3D CAD assembly", refined)
                self.assertIn("stage=3", refined)
                saved = json.loads((base / "motore-v4" / "cad" / "manifest.json").read_text(encoding="utf-8"))
                self.assertEqual(saved["stage"], 3)
        holo_session.close()


class Cycle4ExplainProjectCommandTest(unittest.TestCase):
    def test_engine_and_machine_projects_route_to_agency_and_explain_loads_exploded_holo(self):
        self.assertTrue(commands.recognizes("Crea un progetto di un motore endotermico a 4 cilindri"))
        self.assertTrue(commands.recognizes("Progetta una turbina eolica domestica"))
        self.assertTrue(commands.recognizes("Apri il progetto del motore e spiegami le cose"))
        self.assertTrue(commands.recognizes("Open the engine project and explain the components"))

        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "09 Progetti"
            cad_dir = base / "motore-4c" / "cad"
            cad_dir.mkdir(parents=True)
            (cad_dir / "scene.json").write_text(json.dumps(SAMPLE_SCENE), encoding="utf-8")
            overview = {"projects": [{"id": "eng-1", "title": "Motore 4 Cilindri", "status": "running", "percent": 60,
                                      "counts": {"done": 3, "total": 5}}]}
            detail = {"project": {"id": "eng-1", "title": "Motore 4 Cilindri", "workspace": "motore-4c"}, "blueprint": {"summary": "Motore 4C"}}
            intent = presence.DisplayIntent()
            with mock.patch.object(workspace, "root", return_value=base), \
                 mock.patch.object(commands, "intent", intent), \
                 mock.patch.object(commands.board, "overview", new=mock.AsyncMock(return_value=overview)), \
                 mock.patch.object(service, "detail", new=mock.AsyncMock(return_value=detail)):
                speech, ui = asyncio.run(commands.answer("Apri il progetto del motore e spiegami le cose"))
            self.assertIn("Monoblocco", speech)
            self.assertIn("Albero motore", speech)
            self.assertIn("Pistone 1", speech)
            self.assertIn("holo", ui)
            snap = holo_session.snapshot()
            self.assertEqual(snap["mode"], "anatomy")
            self.assertEqual(snap["command"]["name"], "explode")
        holo_session.close()


if __name__ == "__main__":
    unittest.main()
