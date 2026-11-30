import asyncio
import unittest

from agenti.chat.bench import runner
from agenti.chat.fastlane import track
from agenti.locale import policy


class BenchTest(unittest.TestCase):
    def setUp(self):
        track.reset()
        policy.reset()

    def test_questions_cover_every_class(self):
        classes = {q["class"] for q in runner.load_questions()}
        self.assertEqual(classes, set(runner.CLASSES))

    def test_summary_groups_rows_by_class(self):
        rows = [
            {"class": "simple", "text": "a", "first_s": 1.0, "total_s": 2.0, "pre_model_calls": 2, "agent": "", "error": ""},
            {"class": "simple", "text": "b", "first_s": 3.0, "total_s": 4.0, "pre_model_calls": 0, "agent": "fast_lane", "error": ""},
            {"class": "tools", "text": "c", "first_s": 1.0, "total_s": 1.0, "pre_model_calls": 0, "agent": "", "error": "X"},
        ]
        summary = runner.summarize(rows)
        self.assertEqual(summary["simple"]["n"], 2)
        self.assertEqual(summary["simple"]["first_median_s"], 2.0)
        self.assertEqual(summary["simple"]["lane_share"], 0.5)
        self.assertNotIn("tools", summary)

    def test_offline_run_measures_every_question(self):
        rows = asyncio.run(runner.run_offline(0.01, 0.02, 0.01))
        self.assertEqual(len(rows), len(runner.load_questions()))
        self.assertTrue(all(r["total_s"] >= r["first_s"] > 0 for r in rows))

    def test_global_questions_span_scripts_and_the_lane_serves_them(self):
        questions = [x for x in runner.load_questions() if x["class"] == "global"]
        self.assertGreaterEqual(len({x["lang"] for x in questions}), 10)
        rows = asyncio.run(runner.run_offline(0.01, 0.02, 0.01))
        report = runner.by_language(rows)
        for lang in ("ar", "zh", "ja", "hi", "ru", "sw"):
            self.assertEqual(report[lang]["lane_share"], 1.0, lang)

    def test_render_lists_each_class(self):
        text = runner.render({"simple": {"n": 1, "errors": 0, "first_median_s": 1, "first_max_s": 1, "total_median_s": 1,
                                         "pre_model_calls_median": 0, "lane_share": 0}})
        self.assertIn("simple", text)


if __name__ == "__main__":
    unittest.main()
