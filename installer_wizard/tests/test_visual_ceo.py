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

    def test_choose_returns_none_on_model_error(self):
        async def broken(*_a, **_k):
            raise RuntimeError("down")

        with mock.patch("agenti.brain.llm.generate", broken):
            self.assertIsNone(asyncio.run(ceo.choose("una nuvola")))

    def test_empty_request_skips_model(self):
        self.assertIsNone(asyncio.run(ceo.choose("  ")))
