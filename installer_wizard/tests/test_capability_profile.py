import asyncio
import unittest
from unittest import mock

from agenti.hardware.profile import score, signals


def sig(ram=16.0, cores=8, vram=0.0, local=0, cloud=0, latency=None, stt="offline"):
    return signals.Signals(ram_gb=ram, cores=cores, vram_gb=vram, local_models=local, cloud_ready=cloud,
                           brain_latency_ms=latency, stt_mode=stt)


class CapacityTest(unittest.TestCase):
    def test_capacity_grows_with_every_resource_and_saturates(self):
        base = score.capacity(sig(ram=4, cores=2))
        self.assertLess(base, score.capacity(sig(ram=8, cores=2)))
        self.assertLess(score.capacity(sig(ram=8, cores=2)), score.capacity(sig(ram=8, cores=4)))
        self.assertLess(score.capacity(sig(ram=8, cores=4)), score.capacity(sig(ram=8, cores=4, vram=6)))
        self.assertEqual(score.capacity(sig(ram=64, cores=32, vram=48)), 1.0)

    def test_tiny_board_scores_low(self):
        self.assertLess(score.capacity(sig(ram=1, cores=4)), 0.35)


class RecommendationTest(unittest.TestCase):
    def test_raspberry_with_an_api_key_gets_the_light_profile_and_online_services(self):
        rec = score.recommend(sig(ram=2, cores=4, cloud=1))
        self.assertEqual((rec.profile, rec.brain, rec.stt), ("light", "cloud", "online"))
        self.assertIn("cloud_brain", rec.reasons)
        self.assertIn("no_gpu", rec.reasons)

    def test_strong_machine_with_local_models_gets_everything_local(self):
        rec = score.recommend(sig(ram=32, cores=16, vram=12, local=3))
        self.assertEqual((rec.profile, rec.brain, rec.stt), ("full", "local", "local"))

    def test_slow_local_stack_prefers_a_reachable_cloud_brain(self):
        rec = score.recommend(sig(ram=32, cores=16, vram=12, local=2, cloud=1, latency=9000))
        self.assertEqual(rec.brain, "cloud")
        self.assertIn("slow_brain", rec.reasons)

    def test_without_any_brain_the_profile_stays_light(self):
        rec = score.recommend(sig(ram=32, cores=16, vram=12))
        self.assertEqual((rec.profile, rec.brain), ("light", "none"))
        self.assertIn("no_brain", rec.reasons)

    def test_small_local_model_only_is_flagged_as_such(self):
        rec = score.recommend(sig(ram=4, cores=4, local=1))
        self.assertEqual((rec.brain, rec.stt), ("local_small", "local_small"))

    def test_thresholds_can_be_tuned_from_settings(self):
        weak = sig(ram=8, cores=4, cloud=1)
        self.assertEqual(score.recommend(weak).profile, "light")
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE_FULL_AT": "0.3"}):
            self.assertEqual(score.recommend(weak).profile, "full")
        with mock.patch.dict("os.environ", {"NUXIVA_PROFILE_FULL_AT": "boh"}):
            self.assertEqual(score.recommend(weak).profile, "light")

    def test_result_is_serializable(self):
        data = score.recommend(sig(cloud=1)).to_dict()
        self.assertEqual(set(data), {"capacity", "profile", "brain", "stt", "reasons"})
        self.assertIsInstance(data["reasons"], list)


class CollectTest(unittest.TestCase):
    def test_collect_reads_the_live_sources(self):
        from agenti.brain.brains import brains
        stats = {"a": {"ok": 2, "fail": 0, "avg_ms": 1000}, "b": {"ok": 0, "fail": 3, "avg_ms": 9999}}
        with mock.patch.object(brains, "installed", mock.AsyncMock(return_value=["qwen2.5:7b", "nomic-embed-text"])), \
                mock.patch.object(brains, "stats", stats), \
                mock.patch.object(signals, "_cloud_ready", return_value=2), \
                mock.patch.object(signals, "_vram_gb", return_value=6.0):
            found = asyncio.run(signals.collect())
        self.assertEqual((found.local_models, found.cloud_ready, found.vram_gb), (1, 2, 6.0))
        self.assertEqual(found.brain_latency_ms, 1000.0)

    def test_latency_ignores_models_that_never_answered(self):
        self.assertIsNone(signals._latency({"x": {"ok": 0, "fail": 2, "avg_ms": 50}}))


class RouteTest(unittest.TestCase):
    def test_route_returns_signals_recommendation_and_feature_rows(self):
        from agenti.hardware import api
        from agenti.hardware.profile import choice
        rows = [{"id": "ear", "name": "Ear", "icon": "", "category": "percezione", "light": True}]
        with mock.patch.object(signals, "collect", mock.AsyncMock(return_value=sig(ram=2, cores=4, cloud=1))), \
                mock.patch.object(choice, "feature_rows", return_value=rows), \
                mock.patch.object(choice, "chosen", return_value=False):
            body = asyncio.run(api.recommended_profile("admin"))
        self.assertIn(body["current"], ("full", "light"))
        self.assertFalse(body["chosen"])
        self.assertEqual(body["signals"]["cloud_ready"], 1)
        self.assertEqual(body["recommendation"]["profile"], "light")
        self.assertEqual(body["features"], rows)

    def test_choose_route_rejects_unknown_profiles(self):
        from fastapi import HTTPException
        from agenti.hardware import api

        class Request:
            async def json(self):
                return {"profile": "boh"}

        with self.assertRaises(HTTPException) as caught:
            asyncio.run(api.choose_profile(Request(), "admin"))
        self.assertEqual(caught.exception.status_code, 400)


class ReasonKeysTest(unittest.TestCase):
    def test_every_reason_has_a_translation_in_all_languages(self):
        import json
        from pathlib import Path
        base = Path(signals.__file__).resolve().parents[1] / "language"
        reasons = {"capacity_high", "capacity_low", "no_gpu", "no_brain", "cloud_brain", "local_brain", "slow_brain"}
        for lang in ("it", "en", "fr", "es"):
            found = json.loads((base / f"{lang}.json").read_text(encoding="utf-8"))["profile"]
            self.assertEqual(set(found), reasons, lang)


if __name__ == "__main__":
    unittest.main()
