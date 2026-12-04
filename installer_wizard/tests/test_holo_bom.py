import asyncio
import json
import unittest
from unittest import mock

from agenti.hands.holo import bom, bom_tool, fallback
from agenti.hands.holo.session import Session

SPEC = {"title": "Telaio", "parts": [
    {"name": "vite 1", "shape": "cylinder", "radius": 1, "height": 6, "position": [0, 0, 0], "group": "fissaggi", "metal": True, "color": "#aaaaaa"},
    {"name": "vite 2", "shape": "cylinder", "radius": 1, "height": 6, "position": [10, 0, 0], "group": "fissaggi", "metal": True, "color": "#aaaaaa"},
    {"name": "piastra", "shape": "box", "size": [20, 2, 10], "position": [5, 4, 0], "group": "struttura"}]}


def offline(*_):
    return None


class BomFallbackTest(unittest.TestCase):
    def build(self, extent=200.0):
        with mock.patch("native_module.feature", offline), mock.patch("native_module.python_fallback"):
            return bom.build(fallback.prepare(SPEC), extent)

    def test_identical_parts_are_grouped_with_quantity(self):
        out = self.build()
        self.assertEqual(out["total_parts"], 3)
        groups = {g["group"]: g["items"] for g in out["groups"]}
        self.assertEqual(len(groups["fissaggi"]), 1)
        self.assertEqual(groups["fissaggi"][0]["qty"], 2)
        self.assertEqual(groups["fissaggi"][0]["material_hint"], "metallic")
        self.assertEqual(groups["fissaggi"][0]["provenance"], "estimated")

    def test_dimensions_scale_with_the_requested_extent(self):
        small = self.build(100.0)["groups"][1]["items"][0]["bbox_mm"][0]
        big = self.build(200.0)["groups"][1]["items"][0]["bbox_mm"][0]
        self.assertAlmostEqual(big / small, 2.0, delta=0.05)

    def test_bad_input_is_rejected(self):
        scene = fallback.prepare(SPEC)
        with mock.patch("native_module.feature", offline), mock.patch("native_module.python_fallback"):
            for extent in (0, -1, 2_000_000):
                with self.assertRaises(ValueError):
                    bom.build(scene, extent)
            with self.assertRaises(ValueError):
                bom.build({"parts": []}, 10)
            with self.assertRaises(ValueError):
                bom.build([], 10)


class BomToolTest(unittest.TestCase):
    def run_tool(self, extent, scene):
        fake = Session()
        if scene:
            fake.begin("telaio")
            fake.scene_ready(fake.data["id"], scene, "designed")
        with mock.patch.object(bom_tool, "session", fake), mock.patch("native_module.feature", offline), mock.patch("native_module.python_fallback"):
            return asyncio.run(bom_tool.holo_bom(extent))

    def test_tool_reads_the_scene_on_display(self):
        out = json.loads(self.run_tool("150", fallback.prepare(SPEC)))
        self.assertEqual(out["extent_mm"], 150.0)

    def test_tool_reports_missing_scene_and_bad_values(self):
        self.assertEqual(self.run_tool("150", None), "ERRORE holo_no_scene")
        self.assertEqual(self.run_tool("0", fallback.prepare(SPEC)), "ERRORE holo_bad_model")
        self.assertEqual(self.run_tool("abc", fallback.prepare(SPEC)), "ERRORE holo_bad_model")


if __name__ == "__main__":
    unittest.main()
