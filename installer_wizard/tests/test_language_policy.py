import asyncio
import unittest
from unittest import mock

from agenti.brain.llm import BrainUnavailable
from agenti.locale import policy
from agenti.locale.pivot import Pivot

SAMPLES = {
    "en": "turn on the light",
    "fr": "allume la lumière",
    "ru": "включи свет в комнате",
    "ar": "شغل الضوء في الغرفة",
    "zh": "请打开房间的灯",
    "ja": "部屋の電気をつけて",
    "hi": "कमरे की बत्ती जलाओ",
    "ko": "방의 불을 켜 줘",
    "sw": "washa taa chumbani",
}


class PolicyTests(unittest.TestCase):

    def setUp(self):
        policy.reset()

    def test_routing_language_is_configurable_and_validated(self):
        self.assertEqual(policy.routing_language(), "it")
        with mock.patch.dict("os.environ", {"NUXIVA_PIVOT": "en"}):
            self.assertEqual(policy.routing_language(), "en")
        with mock.patch.dict("os.environ", {"NUXIVA_PIVOT": "zz"}):
            self.assertEqual(policy.routing_language(), "it")

    def test_native_language_needs_no_translation(self):
        route = policy.decide("it")
        self.assertFalse(route.translate_in or route.translate_out)
        with mock.patch.dict("os.environ", {"NUXIVA_PIVOT": "en"}):
            self.assertFalse(policy.decide("en-GB").translate_in)
            self.assertTrue(policy.decide("it").translate_in)

    def test_every_script_is_translated_by_default(self):
        for lang in SAMPLES:
            self.assertTrue(policy.decide(lang).translate_in, lang)

    def test_unreliable_translation_falls_back_to_direct(self):
        for _ in range(6):
            policy.note("sw", False)
        route = policy.decide("sw")
        self.assertFalse(route.translate_in)
        self.assertEqual(route.reason, "unreliable")
        self.assertTrue(policy.decide("ja").translate_in)

    def test_recovery_after_successes(self):
        for _ in range(6):
            policy.note("sw", False)
        for _ in range(6):
            policy.note("sw", True)
        self.assertTrue(policy.decide("sw").translate_in)

    def test_floor_is_tunable_and_bad_values_ignored(self):
        with mock.patch.dict("os.environ", {"NUXIVA_TRANSLATION_FLOOR": "0.99"}):
            self.assertAlmostEqual(policy._floor(), 0.95)
        with mock.patch.dict("os.environ", {"NUXIVA_TRANSLATION_FLOOR": "boh"}):
            self.assertAlmostEqual(policy._floor(), policy.FLOOR)


class PivotPolicyTests(unittest.TestCase):

    def setUp(self):
        policy.reset()
        self.pivot = Pivot()

    def test_prompt_names_the_routing_language(self):
        seen = {}

        async def fake(text, **kwargs):
            seen["system"] = kwargs["system"]
            return "translated"

        with mock.patch("agenti.brain.llm.generate", side_effect=fake), \
                mock.patch.dict("os.environ", {"NUXIVA_PIVOT": "en"}):
            asyncio.run(self.pivot.to_pivot(SAMPLES["ru"], "ru"))
        self.assertIn("English", seen["system"])

    def test_failures_stop_further_calls(self):
        calls = []

        async def broken(text, **kwargs):
            calls.append(text)
            raise BrainUnavailable("giù")

        with mock.patch("agenti.brain.llm.generate", side_effect=broken):
            for index in range(12):
                asyncio.run(self.pivot.to_pivot(f"{SAMPLES['zh']}{index}", "zh"))
        self.assertLess(len(calls), 12)
        self.assertFalse(policy.decide("zh").translate_in)

    def test_scripts_round_trip_through_the_pivot(self):
        async def fake(text, **kwargs):
            return "accendi la luce"

        with mock.patch("agenti.brain.llm.generate", side_effect=fake):
            for lang, text in SAMPLES.items():
                self.assertEqual(asyncio.run(self.pivot.to_pivot(text, lang)), "accendi la luce", lang)


if __name__ == "__main__":
    unittest.main()
