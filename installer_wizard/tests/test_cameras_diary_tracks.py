import asyncio
import unittest
from pathlib import Path
from unittest import mock

from agenti.cameras import detect, diary, options, tools_nvr, tracks

BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-cam-detect"
ROW = {"id": "c-abcd1234", "name": "Ingresso"}
ZONE = [[0.3, 0.3], [1.0, 0.3], [1.0, 1.0], [0.3, 1.0]]


class OptionsTests(unittest.TestCase):
    def test_defaults_and_zone_validation(self):
        base = options.validate({})
        self.assertTrue(base["motion"] and base["auto_widget"] and base["diary"])
        self.assertEqual(options.validate({"visitor_zone": ZONE})["visitor_zone"], ZONE)
        self.assertEqual(options.validate({"visitor_zone": [[0, 0], [2, 2], [1, 1]]})["visitor_zone"], [])
        self.assertEqual(options.validate({"gate_zone": [[0, 0]]})["gate_zone"], [])
        kept = options.validate({}, {"gate_zone": ZONE})
        self.assertEqual(kept["gate_zone"], ZONE)


class DiaryTests(unittest.TestCase):
    def test_compose_strips_control_and_keeps_flags(self):
        with mock.patch.object(detect, "plate", side_effect=lambda t, *_: {"text": t.upper()} if t.startswith("fx") else None):
            text, plates, flags = diary.compose({"description": "Un'auto\x00 rossa", "plates": ["fx123ab", "zzz"], "flags": ["fall", "bogus"]})
        self.assertEqual(plates, ["FX123AB"])
        self.assertEqual(flags, ["fall"])
        self.assertIn("Targhe: FX123AB", text)
        self.assertNotIn("\x00", text)

    def test_skips_housekeeping_kinds(self):
        with mock.patch.object(diary.asyncio, "get_running_loop") as loop:
            diary.schedule({"kind": "offline", "source": "x"})
            loop.assert_not_called()

    def test_transcribe_records_and_rate_limits(self):
        entry = {"source": ROW["id"], "kind": "motion"}
        diary._last.clear()
        with mock.patch.object(diary.live, "all_rows", return_value=[ROW]), \
                mock.patch.object(diary.options, "get", return_value={"diary": True, "room": ""}), \
                mock.patch.object(diary, "describe", mock.AsyncMock(return_value={"description": "Un corriere lascia un pacco", "plates": [], "flags": []})), \
                mock.patch.object(diary, "store") as store:
            first = asyncio.run(diary.transcribe(entry))
            second = asyncio.run(diary.transcribe(entry))
        self.assertIn("pacco", first)
        self.assertEqual(second, "")
        store.assert_called_once()

    def test_diary_off_per_camera(self):
        diary._last.clear()
        with mock.patch.object(diary.live, "all_rows", return_value=[ROW]), mock.patch.object(diary.options, "get", return_value={"diary": False}):
            self.assertEqual(asyncio.run(diary.transcribe({"source": ROW["id"], "kind": "motion"})), "")

    def test_tool_without_hits(self):
        with mock.patch.object(diary, "search", return_value=[]):
            self.assertIn("nessuna annotazione", asyncio.run(tools_nvr.camera_diary("targa")))


@unittest.skipUnless(BIN.exists(), "rilevatori non compilati")
class TrackTests(unittest.TestCase):
    def setUp(self):
        p = mock.patch.object(detect, "BIN", BIN)
        p.start()
        self.addCleanup(p.stop)
        tracks._obs.clear()
        tracks._last.clear()

    def test_approach_opens_widget_once(self):
        now = 1_800_000_000.0
        for i, (t, w, h) in enumerate([(0, 0.1, 0.2), (0.5, 0.14, 0.28), (1.0, 0.2, 0.4)]):
            tracks.feed(ROW["id"], "motion", (0.58, 0.4, w, h), now - 2 + t)
        opts = {"visitor_zone": ZONE, "gate_zone": [], "auto_widget": True}
        with mock.patch.object(tracks, "open_widget") as widget, mock.patch.object(tracks.events, "add") as add:
            self.assertEqual(tracks.evaluate(ROW, opts, now), ["visitor"])
            self.assertEqual(tracks.evaluate(ROW, opts, now + 1), [])
        widget.assert_called_once()
        self.assertEqual(add.call_args.args[0], "visitor")

    def test_no_zone_no_event(self):
        for t in range(4):
            tracks.feed(ROW["id"], "motion", (0.5, 0.4, 0.1 + t * 0.05, 0.2), 1_800_000_000.0 + t)
        self.assertEqual(tracks.evaluate(ROW, {"visitor_zone": [], "gate_zone": [], "auto_widget": True}, 1_800_000_004.0), [])

    def test_parked_car_in_gate_zone(self):
        now = 1_800_000_100.0
        for i in range(10):
            tracks.feed(ROW["id"], "vehicle", (0.5, 0.5, 0.3, 0.2), now - 30 + i * 3)
        with mock.patch.object(tracks, "WINDOW_S", 60.0), mock.patch.object(tracks, "open_widget"), mock.patch.object(tracks.events, "add"):
            self.assertEqual(tracks.evaluate(ROW, {"visitor_zone": [], "gate_zone": ZONE, "auto_widget": True}, now), ["parked"])

    def test_detect_wrappers(self):
        self.assertEqual(detect.plate("fx 123 ab")["text"], "FX123AB")
        self.assertEqual(detect.colors([[200, 20, 20]] * 4)[0]["color"], "red")
        self.assertEqual(detect.covered({"face": 0.9, "left_eye": 0.9, "right_eye": 0.9, "nose": 0.0, "mouth": 0.0}), "lower_face")
        self.assertIsNone(detect.plate("!!"))

    def test_feed_rejects_bad_boxes(self):
        tracks.feed(ROW["id"], "motion", (0.9, 0.9, 0.5, 0.5))
        tracks.feed(ROW["id"], "motion", (0.1, 0.1, 0.0, 0.5))
        self.assertEqual(len(tracks._obs[ROW["id"]]["motion"]), 0)


if __name__ == "__main__":
    unittest.main()
