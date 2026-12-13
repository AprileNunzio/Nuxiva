import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "backend")]

from agenti.cameras import plates


class VehicleAreaTest(unittest.TestCase):
    def test_the_models_boxes_become_areas_of_the_picture(self):
        (left, top, width, height), = plates.areas({"vehicles": [{"box_2d": [140, 747, 783, 920]}]})
        self.assertAlmostEqual(left, 0.717)
        self.assertAlmostEqual(top, 0.11)
        self.assertAlmostEqual(width, 0.233)
        self.assertAlmostEqual(height, 0.703)

    def test_nonsense_is_ignored(self):
        for data in (None, {}, {"vehicles": "car"}, {"vehicles": [{"box_2d": [1, 2]}, {"box_2d": ["a", 0, 1, 2]}, {"box_2d": [5, 5, 6, 6]}]}):
            self.assertEqual(plates.areas(data), [] if data != {} else [])

    def test_only_vehicle_descriptions_ask_for_plates(self):
        self.assertTrue(plates.VEHICLE_WORDS.search("Un'auto nera parcheggiata"))
        self.assertFalse(plates.VEHICLE_WORDS.search("Una persona con la giacca rossa, senza automatismi"))


if __name__ == "__main__":
    unittest.main()
