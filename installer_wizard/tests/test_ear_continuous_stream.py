import asyncio
import os
import sys
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

import numpy as np

EAR = Path(__file__).resolve().parents[1] / "agenti" / "percezione" / "ear"
BACKEND = Path(__file__).resolve().parents[1] / "backend"
for path in (str(EAR), str(BACKEND)):
    if path not in sys.path:
        sys.path.append(path)

import addressee
import endpoint
import live_stream


class EndpointerTests(unittest.TestCase):
    def test_pending_wake_applies_on_next_speech_begin(self):
        ep = endpoint.PyEndpointer(0.65, 2.2, 1.15, 45.0)
        ep.wake()
        ep.begin(0.0)
        self.assertTrue(ep.holding)
        # Brief speech ("Hey Nuxiva") then 1.5s pause before "come stai?"
        t = 0.0
        while t < 0.6:
            self.assertIsNone(ep.frame(t, True))
            t += 0.03
        while t < 2.1:
            self.assertIsNone(ep.frame(t, False))
            t += 0.03
        # User continues with "come stai?"
        while t < 3.0:
            self.assertIsNone(ep.frame(t, True))
            t += 0.03
        reason = None
        while t < 4.5 and reason is None:
            reason = ep.frame(t, False)
            t += 0.03
        self.assertEqual(reason, "silence")

    def test_defaults_support_long_speech_and_wake_tail(self):
        cfg = endpoint.config()
        self.assertGreaterEqual(cfg["wake_hold"], 2.0)
        self.assertGreaterEqual(cfg["wake_tail"], 1.0)
        self.assertGreaterEqual(cfg["max_utterance"], 40.0)


class AddresseeTests(unittest.TestCase):
    def test_wakeword_direct_address_is_directed(self):
        verdict = addressee.evaluate("Hey Nuxiva come stai?", woke=True)
        self.assertTrue(verdict.directed)
        self.assertEqual(verdict.reason, "wakeword")

    def test_talking_to_other_person_by_name_is_ignored(self):
        verdict = addressee.evaluate(
            "Marco, passami il telefono per favore",
            followup=True,
            extra_people={"marco"},
        )
        self.assertFalse(verdict.directed)
        self.assertEqual(verdict.reason, "other_person_vocative")

    def test_human_vocative_and_side_talk_are_ignored(self):
        v1 = addressee.evaluate("Amore hai visto dove ho messo le chiavi?", followup=True)
        self.assertFalse(v1.directed)
        v2 = addressee.evaluate("Aspetta un attimo che arrivo", followup=True)
        self.assertFalse(v2.directed)

    def test_third_person_mention_of_nuxiva_is_ignored(self):
        verdict = addressee.evaluate("Oggi Nuxiva è davvero veloce", followup=True)
        self.assertFalse(verdict.directed)
        self.assertEqual(verdict.reason, "third_person_mention")

    def test_multi_speaker_chatter_filtered_vs_direct_facing_question(self):
        visual_multi = SimpleNamespace(people_count=2, speaker_visible=False, lips_moving=False)
        chatter = addressee.evaluate(
            "Sì esatto",
            followup=True,
            turn={"voices_active": 2, "same_speaker": False, "mixed_speakers": False},
            visual=visual_multi,
        )
        self.assertFalse(chatter.directed)

        visual_facing = SimpleNamespace(people_count=2, speaker_visible=True, lips_moving=True)
        direct = addressee.evaluate(
            "Che tempo fa domani?",
            followup=True,
            turn={"voices_active": 2, "same_speaker": True, "mixed_speakers": False},
            visual=visual_facing,
        )
        self.assertTrue(direct.directed)

    def test_filter_can_be_disabled_via_env(self):
        with mock.patch.dict(os.environ, {"NUXIVA_EAR_ADDRESSEE_FILTER": "0"}):
            verdict = addressee.evaluate("Marco passami il sale", followup=True, extra_people={"marco"})
            self.assertTrue(verdict.directed)
            self.assertEqual(verdict.reason, "filter_disabled")


class ContinuousStreamTests(unittest.IsolatedAsyncioTestCase):
    async def test_stitches_hey_nuxiva_and_come_stai_into_single_turn(self):
        delivered = []
        speaking = {"on": False}

        async def deliver(*args):
            delivered.append(args)

        stream = live_stream.ContinuousStream(lambda: speaking["on"], deliver)
        audio1 = np.zeros(8000, dtype=np.float32)
        audio2 = np.zeros(8000, dtype=np.float32)

        with mock.patch.dict(os.environ, {"NUXIVA_EAR_WAKE_CONTINUE_S": "0.8", "NUXIVA_EAR_COMPLETE_HOLD_S": "0.2"}):
            await stream.push("Hey Nuxiva", "it", 100, audio1, True, False, {"utt": "u1"}, {})
            self.assertEqual(len(delivered), 0)
            await asyncio.sleep(0.05)
            # User continues with "come stai?"
            stream.on_speech_activity()
            await stream.push("come stai?", "it", 120, audio2, False, False, {"utt": "u2"}, {})
            await asyncio.sleep(0.28)

        self.assertEqual(len(delivered), 1)
        full_text, lang, total_ms, combined_audio, woke, *_ = delivered[0]
        self.assertEqual(full_text, "Hey Nuxiva come stai?")
        self.assertEqual(lang, "it")
        self.assertEqual(total_ms, 220)
        self.assertEqual(len(combined_audio), 16000)
        self.assertTrue(woke)

    async def test_long_speech_forced_split_stitches_without_cutting(self):
        delivered = []

        async def deliver(*args):
            delivered.append(args)

        stream = live_stream.ContinuousStream(lambda: False, deliver)
        chunk = np.zeros(16000, dtype=np.float32)

        with mock.patch.dict(os.environ, {"NUXIVA_EAR_COMPLETE_HOLD_S": "0.2"}):
            await stream.push("Hey Nuxiva vorrei spiegarti una cosa lunga perché", "it", 200, chunk, True, False, {"utt": "u1"}, {}, forced_split=True)
            await asyncio.sleep(0.05)
            self.assertEqual(len(delivered), 0)
            await stream.push("oggi ho bisogno di organizzare tutto il progetto.", "it", 180, chunk, False, False, {"utt": "u2"}, {}, forced_split=False)
            await asyncio.sleep(0.28)

        self.assertEqual(len(delivered), 1)
        self.assertIn("perché oggi ho bisogno", delivered[0][0])

    def test_enabled_by_default_and_toggleable(self):
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop("NUXIVA_EAR_CONTINUOUS_STREAM", None)
            os.environ.pop("NUXIVA_EAR_STT_ALGO", None)
            self.assertTrue(live_stream.enabled())
        with mock.patch.dict(os.environ, {"NUXIVA_EAR_CONTINUOUS_STREAM": "0"}):
            self.assertFalse(live_stream.enabled())
        with mock.patch.dict(os.environ, {"NUXIVA_EAR_STT_ALGO": "faster_whisper_batch"}):
            self.assertFalse(live_stream.enabled())


class AnatomyAndMeshTests(unittest.TestCase):
    def test_anatomy_scanner_discovers_modular_stt_and_vad_algorithms(self):
        from anatomy_scanner import AnatomyScanner

        snap = AnatomyScanner().scan()
        slots = {slot["slot"]: slot for slot in snap["slots"]}
        self.assertIn("senses.hearing.stt", slots)
        self.assertIn("senses.hearing.vad", slots)

        stt_ids = {algo["id"] for algo in slots["senses.hearing.stt"]["algorithms"]}
        vad_ids = {algo["id"] for algo in slots["senses.hearing.vad"]["algorithms"]}
        self.assertTrue({"transcript_river_live", "sherpa_onnx_streaming", "faster_whisper_batch", "speech_to_speech_live"} <= stt_ids)
        self.assertTrue({"semantic_turn_addressee", "slm_context_arbiter", "silero_energy_vad"} <= vad_ids)
        self.assertEqual(slots["senses.hearing.stt"]["active_algorithm"], "transcript_river_live")
        self.assertEqual(slots["senses.hearing.vad"]["active_algorithm"], "semantic_turn_addressee")

    def test_mesh_audio_router_selects_most_powerful_server(self):
        from mesh_audio_router import select_best_ear_server

        topology = {
            "nodes": [
                {"id": "esp32-living", "name": "ESP32 Salotto", "type": "micro", "ip": "192.168.1.50", "online": True, "telemetry": {"ram_total_gb": 0.008, "cpu_cores": 2}},
                {"id": "pi-kitchen", "name": "Raspberry Cucina", "type": "compute", "ip": "192.168.1.20", "online": True, "telemetry": {"ram_total_gb": 4, "cpu_cores": 4, "cpu_percent": 30}},
                {"id": "gpu-server", "name": "Server RTX", "type": "compute", "ip": "192.168.1.10", "online": True, "telemetry": {"ram_total_gb": 32, "cpu_cores": 16, "gpu_name": "NVIDIA RTX 4090", "cpu_percent": 15, "ping_ms": 2}},
                {"id": "offline-box", "name": "Spento", "type": "compute", "ip": "192.168.1.99", "online": False, "telemetry": {"ram_total_gb": 64, "cpu_cores": 32, "gpu_name": "NVIDIA H100"}},
            ]
        }
        plan = select_best_ear_server(topology, prefer_tls=False)
        self.assertEqual(plan["target"]["node_id"], "gpu-server")
        self.assertEqual(plan["target"]["ws_url"], "ws://192.168.1.10:8080/ws/ear")
        self.assertEqual(plan["fallbacks"][0]["node_id"], "pi-kitchen")


if __name__ == "__main__":
    unittest.main()
