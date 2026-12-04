import asyncio
import json
import unittest
from unittest import mock

from agenti.hands.holo import commands, view_tool
from agenti.hands.holo.session import Session


def run(coro):
    return asyncio.run(coro)


class ShowTest(unittest.TestCase):
    def test_subject_is_cleaned_and_forwarded_with_mode_and_language(self):
        with mock.patch.object(commands, "start", return_value={"holo": {"id": "x"}}) as start:
            out = run(view_tool.holo_show("  sistema \n solare  ", "anatomy", "fr"))
        self.assertEqual(json.loads(out), {"id": "x"})
        start.assert_called_once_with("sistema solare", "anatomy", "fr")

    def test_unknown_language_falls_back_and_bad_values_are_refused(self):
        with mock.patch.object(commands, "start", return_value={}) as start:
            run(view_tool.holo_show("cuore", "realistic", "xx"))
            self.assertEqual(start.call_args.args[2], "it")
            self.assertEqual(run(view_tool.holo_show("   ")), "ERRORE holo_bad_subject")
            self.assertEqual(run(view_tool.holo_show("cuore", "magico")), "ERRORE holo_bad_mode")
            self.assertEqual(start.call_count, 1)

    def test_very_long_subjects_are_cut(self):
        with mock.patch.object(commands, "start", return_value={}) as start:
            run(view_tool.holo_show("a" * 500))
        self.assertEqual(len(start.call_args.args[0]), view_tool.SUBJECT_MAX)


class ViewTest(unittest.TestCase):
    def setUp(self):
        self.fake = Session()
        patcher = mock.patch.object(view_tool, "session", self.fake)
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_view_and_mode_need_an_active_scene_and_known_names(self):
        self.assertEqual(run(view_tool.holo_view("explode")), "ERRORE holo_no_scene")
        self.assertEqual(run(view_tool.holo_mode("realistic")), "ERRORE holo_no_scene")
        self.fake.begin("cuore")
        self.assertEqual(run(view_tool.holo_view("vola")), "ERRORE holo_bad_command")
        self.assertEqual(run(view_tool.holo_mode("vola")), "ERRORE holo_bad_mode")
        out = json.loads(run(view_tool.holo_view("explode")))
        self.assertEqual(out["command"]["name"], "explode")
        self.assertEqual(json.loads(run(view_tool.holo_mode("anatomy")))["mode"], "anatomy")


if __name__ == "__main__":
    unittest.main()
