import unittest
from unittest import mock

from agenti.cameras import tune


class TuneTests(unittest.TestCase):
    def test_plan_groups_supported_topics_only(self):
        advice = [
            {"stream": "p1", "topic": "bitrate", "current": 8000, "wanted": 2048},
            {"stream": "p1", "topic": "fps", "current": 30, "wanted": 25},
            {"stream": "p2", "topic": "resolution", "current": 1, "wanted": 2},
            {"stream": "p3", "topic": "bitrate", "current": 1, "wanted": "x"},
        ]
        self.assertEqual(tune.plan(advice), {"p1": {"bitrate_kbps": 2048, "fps": 25}})
        self.assertEqual(tune.plan(None), {})

    def test_webcam_and_missing_url_are_refused(self):
        with mock.patch.dict(tune.cameras.items, {"a": {"kind": "webcam", "url": "0"}, "b": {"kind": "rtsp", "url": ""}}, clear=True):
            for cid in ("a", "b", "zz"):
                with self.assertRaises(tune.TuneError):
                    tune.access(cid)

    def test_access_decodes_credentials_without_leaking_to_argv(self):
        cam = {"kind": "rtsp", "url": "rtsp://us%40er:p%3Aw@192.168.1.9:554/live"}
        with mock.patch.dict(tune.cameras.items, {"a": cam}, clear=True):
            request = tune.access("a")
        self.assertEqual((request["host"], request["user"], request["password"]), ("192.168.1.9", "us@er", "p:w"))

    def test_dry_run_does_not_call_apply(self):
        found = {"result": {"advice": [{"stream": "p1", "topic": "fps", "current": 30, "wanted": 25}]}}
        cam = {"kind": "rtsp", "url": "rtsp://u:p@192.168.1.9/live"}
        with mock.patch.dict(tune.cameras.items, {"a": cam}, clear=True), \
                mock.patch.object(tune.wizard_runner, "run", return_value=found), \
                mock.patch.object(tune, "apply") as apply:
            data = tune.run("a", dry=True)
        apply.assert_not_called()
        self.assertEqual(data, {"changes": {"p1": {"fps": 25}}, "applied": []})
