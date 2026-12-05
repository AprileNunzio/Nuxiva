import asyncio
import unittest
from unittest import mock

from agenti.agent import grounding
from agenti.brain.llm import BrainUnavailable


class GroundingFallbackTest(unittest.TestCase):
    def judge(self, text: str) -> bool:
        grounding.cache.clear()
        with mock.patch.object(grounding, "generate", mock.AsyncMock(side_effect=asyncio.TimeoutError())):
            return asyncio.run(grounding.needs_lookup(text))

    def test_explicit_web_searches_still_need_a_lookup_when_the_brain_is_slow(self):
        self.assertTrue(self.judge("cerca online le ultime notizie su SpaceX"))
        self.assertTrue(self.judge("search the web for the latest Mars mission"))
        self.assertTrue(self.judge("busca en internet el horario del museo"))

    def test_ordinary_requests_stay_with_the_model_when_the_brain_is_slow(self):
        self.assertFalse(self.judge("come si fa la pizza napoletana?"))
        self.assertFalse(self.judge("cerca il file del preventivo"))

    def test_explicit_searches_do_not_wait_for_the_model(self):
        grounding.cache.clear()
        judge = mock.AsyncMock(return_value={"lookup": False})
        with mock.patch.object(grounding, "generate", judge):
            self.assertTrue(asyncio.run(grounding.needs_lookup("cerca online le ultime notizie su SpaceX")))
        judge.assert_not_called()

    def test_the_fallback_is_not_cached(self):
        with mock.patch.object(grounding, "generate", mock.AsyncMock(side_effect=BrainUnavailable("busy"))):
            grounding.cache.clear()
            asyncio.run(grounding.needs_lookup("cerca online le notizie"))
        self.assertEqual(len(grounding.cache), 0)


if __name__ == "__main__":
    unittest.main()
