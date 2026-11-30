import unittest
from unittest import mock

from agenti.chat import interrupt, layout
from agenti.chat.shaping import context, decide, learner
from agenti.chat.shaping.decide import Context
from agenti.chat.shaping.measure import measure, sentences

LONG = " ".join(f"Questa è la frase numero {n} della risposta." for n in range(1, 30))


class MeasureTest(unittest.TestCase):
    def test_sentences_split_on_latin_and_cjk_punctuation(self):
        self.assertEqual(len(sentences("Uno. Due! Tre? Quattro…")), 4)
        self.assertEqual(len(sentences("今日は晴れです。明日は雨です。")), 2)
        self.assertEqual(sentences("Pi vale 3.14 circa."), ("Pi vale 3.14 circa.",))

    def test_bullets_and_code_blocks_are_counted(self):
        found = measure("Intro\n- uno\n- due\n1. tre\n```py\nx=1\n```")
        self.assertEqual((found.bullets, found.code_blocks), (3, 1))


class BudgetTest(unittest.TestCase):
    def test_neutral_context_keeps_the_classic_budget(self):
        self.assertEqual(decide.budget(Context()), 320)
        self.assertEqual(decide.gain(Context()), 1.0)

    def test_interruptions_shorten_and_follow_ups_lengthen(self):
        base = decide.budget(Context())
        self.assertLess(decide.budget(Context(interrupt_rate=1.0)), base)
        self.assertGreater(decide.budget(Context(followup_rate=1.0)), base)

    def test_night_and_company_make_answers_quieter_and_shorter(self):
        day = Context(hour=14.0, alone=True)
        night = Context(hour=2.0, alone=True)
        company = Context(hour=14.0, alone=False)
        self.assertLess(decide.gain(night), decide.gain(day))
        self.assertLess(decide.gain(company), decide.gain(day))
        self.assertLess(decide.budget(night), decide.budget(day))
        self.assertGreater(decide.gain(night), 0.4)

    def test_night_wraps_around_midnight(self):
        self.assertAlmostEqual(decide.night_level(23.5), decide.night_level(4.5), places=2)
        self.assertEqual(decide.night_level(14.0), 0.0)

    def test_text_channels_get_a_larger_budget(self):
        self.assertGreater(decide.budget(Context(channel="text")), decide.budget(Context(channel="voice")))

    def test_budget_is_tunable_and_never_below_the_floor(self):
        with mock.patch.dict("os.environ", {"NUXIVA_REPLY_BUDGET": "500"}):
            self.assertEqual(decide.budget(Context()), 500)
        with mock.patch.dict("os.environ", {"NUXIVA_REPLY_BUDGET": "boh"}):
            self.assertEqual(decide.budget(Context()), 320)
        with mock.patch.dict("os.environ", {"NUXIVA_REPLY_BUDGET": "5"}):
            self.assertEqual(decide.budget(Context(interrupt_rate=1.0)), decide.MIN_BUDGET)


class ShapeTest(unittest.TestCase):
    def test_short_answers_are_spoken_whole(self):
        shaped = decide.shape(Context(), measure("Parigi."), "Parigi.")
        self.assertFalse(shaped.full)
        self.assertEqual(shaped.speak, "Parigi.")

    def test_long_answers_are_split_into_a_spoken_part_within_budget(self):
        shaped = decide.shape(Context(), measure(LONG), LONG)
        self.assertTrue(shaped.full)
        self.assertLessEqual(len(shaped.speak), shaped.budget * 2)
        self.assertTrue(shaped.speak.startswith("Questa è la frase numero 1"))
        self.assertLess(len(shaped.speak), len(LONG))

    def test_a_tighter_context_speaks_less(self):
        calm = decide.shape(Context(), measure(LONG), LONG)
        tight = decide.shape(Context(interrupt_rate=1.0, hour=2.0), measure(LONG), LONG)
        self.assertLess(len(tight.speak), len(calm.speak))

    def test_bullets_and_code_always_go_to_the_display(self):
        text = "Ecco:\n- a\n- b\n- c"
        self.assertTrue(decide.shape(Context(), measure(text), text).full)
        code = "Prova\n```py\nx=1\n```"
        self.assertTrue(decide.shape(Context(), measure(code), code).full)

    def test_one_huge_sentence_is_cut_on_a_space(self):
        text = " ".join(["parola"] * 400) + "."
        shaped = decide.shape(Context(), measure(text), text)
        self.assertTrue(shaped.speak.endswith("…"))
        self.assertLessEqual(len(shaped.speak), shaped.budget * 2 + 1)

    def test_text_without_sentences_is_left_alone(self):
        self.assertFalse(decide.shape(Context(), measure(""), "").full)


class LearnerTest(unittest.TestCase):
    def setUp(self):
        learner.reset()

    def test_interruptions_raise_the_rate_and_calm_turns_lower_it(self):
        for _ in range(5):
            learner.flag_interrupt("d")
            learner.note_turn("d", False)
        high = learner.rates("d")[0]
        self.assertGreater(high, 0.5)
        for _ in range(10):
            learner.note_turn("d", False)
        self.assertLess(learner.rates("d")[0], high)

    def test_follow_ups_are_tracked_per_device(self):
        for _ in range(4):
            learner.note_turn("a", True)
        self.assertGreater(learner.rates("a")[1], 0.5)
        self.assertEqual(learner.rates("b"), (0.0, 0.0))

    def test_remembering_an_interruption_flags_the_device(self):
        interrupt.remember("dev", "detto", "non detto")
        learner.note_turn("dev", False)
        self.assertGreater(learner.rates("dev")[0], 0.0)

    def test_device_table_is_bounded(self):
        for n in range(learner.MAX_DEVICES + 20):
            learner.note_turn(f"d{n}", False)
        self.assertLessEqual(len(learner._rates), learner.MAX_DEVICES)


class ContextTest(unittest.TestCase):
    def setUp(self):
        learner.reset()

    def test_telegram_is_a_text_channel_and_displays_are_voice(self):
        self.assertEqual(context.channel_of("telegram:42"), "text")
        self.assertEqual(context.channel_of("display-1"), "voice")

    def test_build_reads_learned_rates_and_presence(self):
        with mock.patch.object(context, "_alone", return_value=False):
            built = context.build("dev", "ana", True)
        self.assertFalse(built.alone)
        self.assertGreater(built.followup_rate, 0.0)

    def test_layout_follows_the_active_context(self):
        marker = context.activate(Context(interrupt_rate=1.0, hour=2.0))
        try:
            tight, _ = layout.plan_text(LONG, "domanda")
        finally:
            context.release(marker)
        calm, _ = layout.plan_text(LONG, "domanda")
        self.assertLess(len(tight), len(calm))

    def test_short_replies_stay_a_face(self):
        speech, ui = layout.plan_text("Parigi.", "capitale?")
        self.assertEqual((speech, ui), ("Parigi.", {"mode": "face"}))


if __name__ == "__main__":
    unittest.main()
