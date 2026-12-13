import sys
import unittest
from pathlib import Path
from unittest import mock

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT), str(ROOT / "backend")]

from agenti.cameras import motion, tracks

ZONE = [[0.4, 0.8], [0.6, 0.8], [0.6, 1.0], [0.4, 1.0]]


class DoorbellAreaTest(unittest.TestCase):
    def setUp(self):
        self.still = np.zeros((90, 160), dtype=np.int16)

    def test_movement_at_the_intercom_counts(self):
        frame = self.still.copy()
        frame[75:88, 68:92] = 200
        self.assertTrue(motion.at_door(self.still, frame, ZONE))

    def test_movement_elsewhere_and_light_changes_do_not(self):
        street = self.still.copy()
        street[10:40, 10:60] = 200
        self.assertFalse(motion.at_door(self.still, street, ZONE))
        self.assertFalse(motion.at_door(self.still, self.still + 200, ZONE))
        self.assertFalse(motion.at_door(self.still, street, []))

    def test_the_camera_opens_once_until_the_cooldown_passes(self):
        row = {"id": "c-test-door", "name": "Door"}
        with mock.patch.object(tracks, "open_widget") as opened, mock.patch.object(tracks.events, "add"):
            self.assertTrue(tracks.visitor(row, {}, now=1000.0))
            self.assertFalse(tracks.visitor(row, {}, now=1010.0))
        opened.assert_called_once()


class DoorbellRingTest(unittest.TestCase):
    def test_a_ring_opens_the_door_cameras_once(self):
        rows = [{"id": "c-door", "name": "Door"}, {"id": "c-garden", "name": "Garden"}]
        saved = {"c-door": {"visitor_zone": ZONE}, "c-garden": {"visitor_zone": []}}
        with mock.patch("agenti.cameras.live.all_rows", return_value=rows), \
                mock.patch("agenti.cameras.options.read", return_value=saved), \
                mock.patch.object(tracks, "open_widget") as opened, mock.patch.object(tracks, "_rang", 0.0):
            self.assertEqual(tracks.ring(500.0, now=505.0), 1)
            self.assertEqual(tracks.ring(500.0, now=506.0), 0)
            self.assertEqual(tracks.ring(600.0, now=900.0), 0)
        opened.assert_called_once()


if __name__ == "__main__":
    unittest.main()
