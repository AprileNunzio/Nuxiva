import ast
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[1]
for extra in (ROOT, ROOT / "backend", ROOT / "agenti"):
    if str(extra) not in sys.path:
        sys.path.insert(0, str(extra))

from agenti.agency import blender_forge, cad_pipeline, commands as agency_commands, tools as agency_tools
from agenti.agency.presence import DisplayIntent
from agenti.chat import context as chat_context
from agenti.desktop import ownership
from agenti.hands.holo.session import Session


class BlenderForgeSandboxTests(unittest.TestCase):
    def test_valid_procedural_script_assembles_and_parses(self):
        body = (
            "red = mat('crimson', '#a81414', metallic=0.88, roughness=0.2, coat=0.7)\n"
            "glow = mat('arc', '#66f2ff', metallic=0.1, roughness=0.1, emission='#66f2ff', emission_strength=6.0)\n"
            "armor_plate('Corazza Petto', size=(0.34, 0.03, 0.28), loc=(0, -0.11, 1.32), mat=red, group='Torso', info='Lega titanio-oro')\n"
            "ring_reactor('Reattore Arc', radius=0.06, depth=0.03, loc=(0, -0.14, 1.32), housing_mat=red, glow_mat=glow, group='Energia', info='Generatore 3 GJ/s')\n"
            "servo_joint('Spalla', radius=0.06, width=0.08, loc=(0.22, 0.0, 1.42), housing_mat=red, mirror_x=True, group='Attuatori', info='Servo brushless 120 Nm')\n"
        )
        full = blender_forge.assemble_script(body)
        ast.parse(full)
        self.assertIn("PARTS_META", full)
        self.assertIn("export_scene.gltf", full)

    def test_rejects_unsafe_constructs(self):
        bad_samples = [
            "import os\nos.system('id')",
            "import subprocess\nsubprocess.Popen(['ls'])",
            "open('/etc/passwd').read()",
            "eval('1+1')",
            "while True:\n    pass",
            "x = ().__class__.__bases__",
            "bpy.ops.wm.save_as_mainfile(filepath='/tmp/x.blend')",
        ]
        for sample in bad_samples:
            with self.assertRaises(blender_forge.UnsafeBlenderCode, msg=sample):
                blender_forge.validate_blender_code(sample)


class HoloAssetAndSatelliteIsolationTests(unittest.TestCase):
    def test_register_and_resolve_glb_asset_zero_trust(self):
        sess = Session()
        with tempfile.TemporaryDirectory() as tmp:
            glb = Path(tmp) / "ironman.glb"
            glb.write_bytes(b"glTF" + b"\x00" * 200)
            txt = Path(tmp) / "secret.txt"
            txt.write_text("nope", encoding="utf-8")
            url = sess.register_asset(glb)
            self.assertTrue(url.startswith("/api/hands/display/holo/project_asset/"))
            token = url.rsplit("/", 1)[-1]
            self.assertEqual(sess.asset_path(token), glb.resolve())
            self.assertIsNone(sess.asset_path("../etc/passwd"))
            self.assertIsNone(sess.asset_path("0" * 24))
            with self.assertRaises(ValueError):
                sess.register_asset(txt)

    def test_multi_satellite_holo_isolation(self):
        sess = Session()
        sid_studio = sess.begin("Armatura Iron Man", "realistic", device="kiosk")
        sess.scene_ready(sid_studio, {"title": "Armatura Iron Man", "parts": []}, "exact")
        sid_luca = sess.begin("Sistema Solare", "anatomy", device="camera_luca")
        sess.scene_ready(sid_luca, {"title": "Sistema Solare", "parts": []}, "designed")
        studio = sess.snapshot(device="kiosk")
        luca = sess.snapshot(device="camera_luca")
        cucina = sess.snapshot(device="cucina")
        self.assertTrue(studio["active"])
        self.assertEqual(studio["subject"], "Armatura Iron Man")
        self.assertTrue(luca["active"])
        self.assertEqual(luca["subject"], "Sistema Solare")
        self.assertFalse(cucina["active"])
        self.assertIsNone(cucina["scene"])
        self.assertEqual(sess.active_devices(), ["camera_luca", "kiosk"])

    def test_admin_maps_to_studio_kiosk_without_affecting_rooms(self):
        sess = Session()
        tok = chat_context.device.set("admin")
        try:
            sid = sess.begin("Motore V4", "realistic")
            sess.scene_ready(sid, {"title": "Motore V4", "parts": []}, "exact")
        finally:
            chat_context.device.reset(tok)
        self.assertEqual(sess.snapshot(device="kiosk")["subject"], "Motore V4")
        self.assertFalse(sess.snapshot(device="salotto")["active"])

    def test_agency_display_intent_and_ownership_lens_isolation(self):
        di = DisplayIntent()
        di.push("project", "ironman-1", device="kiosk", owner="user:dad")
        di.push("project", "ricette-2", device="cucina", owner="user:mom")
        studio = di.for_device("kiosk")
        kitchen = di.for_device("cucina")
        bedroom = di.for_device("camera_luca")
        self.assertEqual(studio["id"], "ironman-1")
        self.assertEqual(kitchen["id"], "ricette-2")
        self.assertIsNone(bedroom)
        redacted_for_mom = ownership.lens({"agency": studio, "desk": []}, "user:mom")
        self.assertIsNone(redacted_for_mom["agency"])
        visible_for_dad = ownership.lens({"agency": studio, "desk": []}, "user:dad")
        self.assertEqual(visible_for_dad["agency"]["id"], "ironman-1")

    def test_attach_project_asset_populates_scene_asset(self):
        sess = Session()
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            cad_dir = root / "cad"
            cad_dir.mkdir()
            glb = cad_dir / "armatura.glb"
            glb.write_bytes(b"glTF" + b"\x00" * 256)
            with patch("agenti.agency.workspace.folder", return_value=root), patch("agenti.hands.holo.session.session", sess):
                enriched = cad_pipeline.attach_project_asset("proj", "cad/armatura.glb", "Armatura Iron Man", {"title": "Armatura", "parts": []}, engine="blender_forge")
            self.assertIn("asset", enriched)
            self.assertEqual(enriched["asset"]["score"], 96)
            self.assertIn("/api/hands/display/holo/project_asset/", enriched["asset"]["url"])

    def test_explain_command_supports_apri_e_spiegami_and_cad_subject_guard(self):
        found_it = agency_commands.detect("Apri e spiegami il progetto Armatura Robotica Iron Man Mark")
        self.assertIsNotNone(found_it)
        self.assertEqual(found_it[1], "explain")
        self.assertIn("Armatura Robotica Iron Man Mark", agency_commands._query_name(found_it[2]))
        found_en = agency_commands.detect("Open and explain the project Iron Man Armor")
        self.assertIsNotNone(found_en)
        self.assertEqual(found_en[1], "explain")
        ctx = agency_tools.Context(project_id="p1", folder="Armatura Robotica Iron Man Mark bf32a7", task="create-3d-cad")
        resolved = agency_tools._resolve_cad_subject("detailed 3D assembly description with dimensions", ctx)
        self.assertIn("Armatura Robotica Iron Man Mark", resolved)


if __name__ == "__main__":
    unittest.main()
