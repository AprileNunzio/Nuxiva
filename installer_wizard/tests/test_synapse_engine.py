from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
EAR_DIR = ROOT / "agenti" / "percezione" / "ear"
for p in (str(ROOT), str(EAR_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

import ambient_events
import audio_bus
import synapse_engine


class SynapseEngineTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.hub = synapse_engine.SynapseCognitiveHub(store_path=Path(self._tmp.name) / "synapse.json")

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_ambient_classifier_detects_car_alarm_and_glass(self) -> None:
        sr = 16000
        t = np.arange(sr, dtype=np.float32) / sr
        ramp = np.linspace(0.05, 0.35, sr, dtype=np.float32)
        car = ramp * np.sin(2.0 * np.pi * 95.0 * t)
        car_ev = [e["event"] for e in ambient_events.ambient_classifier.classify(car)]
        self.assertIn("car_approaching", car_ev)

        alarm = (0.25 * np.sin(2.0 * np.pi * 3000.0 * t)).astype(np.float32)
        alarm_ev = [e["event"] for e in ambient_events.ambient_classifier.classify(alarm)]
        self.assertIn("smoke_alarm", alarm_ev)

        glass = np.zeros(sr, dtype=np.float32)
        burst = np.arange(200, dtype=np.float32) / sr
        glass[4000:4200] = 0.8 * np.sin(2.0 * np.pi * 4500.0 * burst)
        glass_ev = [e["event"] for e in ambient_events.ambient_classifier.classify(glass)]
        self.assertIn("glass_break", glass_ev)

    def test_spreading_activation_coat_and_car_saves_llm_tokens(self) -> None:
        rep = self.hub.evaluate(
            {
                "heavy_coat": "true",
                "car_approaching": "true",
                "is_environment_in_danger": "false",
                "is_person_in_danger": "false",
            },
            novelty_score=0.15,
        )
        self.assertEqual(rep["route"], "local_reflex")
        self.assertTrue(rep["saved_llm_call"])
        self.assertGreater(rep["total_inquiries"], 20)
        nodes = {a["node"] for a in rep["activations"]}
        self.assertIn("cold_outside", nodes)
        self.assertIn("check_home_heating", nodes)
        self.assertIn("prewarm_entry_camera", nodes)

    def test_p0_danger_conflict_and_llm_fallback_routing(self) -> None:
        r_safe = self.hub.evaluate({"smoke_alarm": "true", "is_environment_in_danger": "true"}, novelty_score=0.9)
        self.assertEqual(r_safe["route"], "immediate_safety")
        self.assertTrue(r_safe["saved_llm_call"])

        r_conf = self.hub.evaluate({"is_person_known": "conflict"}, novelty_score=0.2)
        self.assertEqual(r_conf["route"], "ask_user_clarification")
        self.assertEqual(r_conf["conflict_count"], 1)

        r_llm = self.hub.evaluate({}, novelty_score=0.85)
        self.assertEqual(r_llm["route"], "call_llm")
        self.assertFalse(r_llm["saved_llm_call"])

    def test_distillation_reinforcement_and_episodic_recall(self) -> None:
        self.hub.distill_edge("wet_shoes", "suggest_towel", 0.72)
        boosted = self.hub.reinforce("wet_shoes", "suggest_towel", True)
        self.assertIsNotNone(boosted)
        self.assertGreater(boosted, 0.75)

        self.hub.record_sighting("angelika", "living_room", ["marco"], now=100.0)
        self.hub.record_sighting("angelika", "kitchen", ["marco"], now=200.0)
        recalled = self.hub.recall_person("angelika")
        self.assertIsNotNone(recalled)
        self.assertEqual(recalled["sightings"], 2)
        self.assertEqual(recalled["last_room"], "kitchen")
        self.assertEqual(recalled["top_companions"][0][0], "marco")

        self.assertTrue(self.hub.remove_edge("wet_shoes", "suggest_towel"))

    def test_multi_stem_bus_detects_emergency_on_residual_and_suppresses_tv(self) -> None:
        sr = 16000
        t = np.arange(sr, dtype=np.float32) / sr
        alarm = (0.28 * np.sin(2.0 * np.pi * 3000.0 * t)).astype(np.float32)
        bus = audio_bus.MultiStemAudioBus(hub=self.hub)

        real = bus.process_frame(alarm, speech_stem=np.zeros_like(alarm), is_media=False, now=100.0)
        self.assertEqual(real["suppressed_by_media"], [])
        self.assertIsNotNone(real["synapse"])
        self.assertEqual(real["synapse"]["route"], "immediate_safety")

        tv = bus.process_frame(alarm, speech_stem=np.zeros_like(alarm), is_media=True, now=101.0)
        self.assertIn("smoke_alarm", tv["suppressed_by_media"])
        self.assertIsNone(tv["synapse"])

    def test_predictive_delta_activity_and_debounce(self) -> None:
        r1 = self.hub.evaluate_predictive({"heavy_coat": "true"}, current_activity="organizing_wardrobe", novelty_score=0.1)
        self.assertIn("heavy_coat", r1["suppressed_cues"])
        r2 = self.hub.evaluate_predictive({"heavy_coat": "true"}, current_activity="organizing_wardrobe", novelty_score=0.1)
        self.assertTrue(r2["skipped_unchanged"])
        self.assertEqual(r2["prediction_error"], 0.0)

        self.assertEqual(self.hub.debounce_event("cough_detected", 0.7, now=10.0, is_p0=False), "unknown")
        self.assertEqual(self.hub.debounce_event("cough_detected", 0.72, now=10.5, is_p0=False), "true")
        self.assertEqual(self.hub.debounce_event("smoke_alarm", 0.95, now=11.0, is_p0=True), "true")


if __name__ == "__main__":
    unittest.main()
