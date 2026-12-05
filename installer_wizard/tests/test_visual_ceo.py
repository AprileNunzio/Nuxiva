import asyncio
import unittest
from unittest import mock

from agenti.visual_router import ceo


class VisualCeoTest(unittest.TestCase):
    def test_parse_accepts_only_known_engines(self):
        self.assertEqual(ceo.parse({"engine": "diorama"}), "diorama")
        self.assertIsNone(ceo.parse({"engine": "unknown"}))
        self.assertIsNone(ceo.parse({"engine": None}))
        self.assertIsNone(ceo.parse("diorama"))

    def test_choose_uses_model_reply(self):
        async def fake(*_a, **_k):
            return {"engine": "gaussian_splat"}

        with mock.patch("agenti.brain.llm.generate", fake):
            self.assertEqual(asyncio.run(ceo.choose("una nuvola")), "gaussian_splat")

    def test_without_the_brain_a_request_another_feature_recognises_is_deferred(self):
        async def broken(*_a, **_k):
            raise RuntimeError("down")

        with mock.patch("agenti.brain.llm.generate", broken),                 mock.patch("agenti.chat.intents.detect_intent", return_value="weather"):
            self.assertEqual(asyncio.run(ceo.choose("il meteo dei prossimi giorni")), ceo.DEFER)
        with mock.patch("agenti.brain.llm.generate", broken),                 mock.patch("agenti.chat.intents.detect_intent", return_value="conversation"):
            self.assertIsNone(asyncio.run(ceo.choose("una nuvola")))

    def test_live_data_requests_are_deferred_to_other_capabilities(self):
        self.assertEqual(ceo.parse({"engine": "defer"}), ceo.DEFER)

        async def defer(*_a, **_k):
            return {"engine": "defer"}

        from agenti.particles import show
        with mock.patch("agenti.brain.llm.generate", defer),                 mock.patch.object(show, "enabled", return_value=True),                 mock.patch.object(show.morphogenesis, "extract_visual_concept", return_value="mappa di Roma"),                 mock.patch.object(show, "ensure_visual") as visual:
            self.assertIsNone(asyncio.run(show.ensure_visual_routed("fammi vedere la mappa di Roma")))
        visual.assert_not_called()

    def test_empty_request_skips_model(self):
        self.assertIsNone(asyncio.run(ceo.choose("  ")))
