from __future__ import annotations

import asyncio
import base64
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import numpy as np

ROOT = Path(__file__).resolve().parents[1]
EAR_DIR = ROOT / "agenti" / "percezione" / "ear"
for p in (str(ROOT), str(EAR_DIR)):
    if p not in sys.path:
        sys.path.insert(0, p)

import acoustic_backbone
import acoustic_baseline
import audio_bus
import av_fusion
import echo_canceller
import live_sound
import neural_separator
import playback_monitor
import spatial
import stem_masks
import synapse_engine

SR = 16000


def _tone(freq: float, seconds: float, amp: float = 0.28) -> np.ndarray:
    t = np.arange(int(SR * seconds), dtype=np.float32) / SR
    return (amp * np.sin(2.0 * np.pi * freq * t)).astype(np.float32)


def _echo_of(ref: np.ndarray, gain: float = 0.7, delay: int = 24) -> np.ndarray:
    kernel = np.zeros(400)
    kernel[delay] = gain
    kernel[200] = gain * 0.3
    return np.convolve(ref, kernel)[:ref.size].astype(np.float32)


class FakeChannels:
    def __init__(self, first: np.ndarray, second: np.ndarray, name_a: str = "kitchen_mic", name_b: str = "living_mic") -> None:
        self.first, self.second = first, second
        self.name_a, self.name_b = name_a, name_b

    def recent(self, samples: int):
        def pcm(x: np.ndarray) -> bytes:
            return (np.clip(x[-samples:], -1, 1) * 32767).astype("<i2").tobytes()
        return [(self.name_a, 12.0, pcm(self.first)), (self.name_b, 4.0, pcm(self.second))]


class FakeDanger:
    def frame(self, frame, media, speaking):
        return []


class FakeSession:
    def __init__(self) -> None:
        self.sent: list[dict] = []
        self.danger = FakeDanger()
        self.nuxiva_speaking = False
        self.channels = None

    async def broadcast(self, **event) -> None:
        self.sent.append(event)


class FakeOnnx:
    class _Input:
        name = "waveform"
        shape = [None]

    def get_inputs(self):
        return [self._Input()]

    def run(self, _outputs, feeds):
        scores = np.zeros((3, 6), dtype=np.float32)
        scores[1, 2] = 0.8
        scores[1, 4] = 0.75
        scores[1, 5] = 0.65
        return [scores]


class FakeSeparatorOnnx:
    class _Input:
        name = "mix"
        shape = [1, None]

    def get_inputs(self):
        return [self._Input()]

    def run(self, _outputs, feeds):
        mix = feeds["mix"]
        arr = mix[0] if mix.ndim == 2 else mix
        return [np.stack([arr * 0.6, arr * 0.25, arr * 0.15], axis=0)[None, :, :]]


class DspTests(unittest.TestCase):
    def test_echo_canceller_converges_and_keeps_near_end(self) -> None:
        rng = np.random.default_rng(7)
        ref = (rng.standard_normal(SR * 4) * 0.1).astype(np.float32)
        near = np.zeros_like(ref)
        near[40000:44000] = 0.05 * np.sin(np.arange(4000) * 0.3)
        mic = _echo_of(ref) + near
        result = echo_canceller.PartitionedEchoCanceller().process(mic, ref)
        late = slice(SR * 2, SR * 2 + 16000)
        self.assertGreater(echo_canceller._erle(mic[late] - near[late], result.residual[late] - near[late]), 15.0)
        self.assertAlmostEqual(float(np.std(result.residual[40500:43500])), 0.0354, delta=0.01)

    def test_soft_masks_sum_back_to_raw(self) -> None:
        rng = np.random.default_rng(3)
        raw = (rng.standard_normal(8000) * 0.1).astype(np.float32)
        stems = stem_masks.split_stems(raw, raw * 0.5, raw * 0.2)
        total = stems.speech + stems.media + stems.ambient
        self.assertLess(float(np.max(np.abs(total - raw))), 1e-4)
        self.assertAlmostEqual(stems.speech_share + stems.media_share + stems.ambient_share, 1.0, places=3)
        self.assertGreater(stems.speech_share, stems.media_share)

    def test_doa_beamforming_nulling_and_zone_mapping(self) -> None:
        rng = np.random.default_rng(5)
        sig = (rng.standard_normal(8000) * 0.2).astype(np.float32)
        doa = spatial.GccPhatDoa(spacing_m=0.1)
        left = doa.estimate(sig, np.roll(sig, 2))
        right = doa.estimate(sig, np.roll(sig, -2))
        self.assertTrue(left.reliable and right.reliable)
        self.assertEqual(abs(left.lag_samples), 2)
        bf = spatial.DelayAndSumBeamformer()
        steered = bf.steer([sig, np.roll(sig, 2)], -2)
        self.assertGreater(float(np.std(steered)), 0.15)
        nulled = bf.null_static([sig, np.roll(sig, 2)], -2)
        self.assertLess(float(np.std(nulled)), 0.05)
        zones = spatial.ZoneMapper([("kitchen", 20.0, 90.0), ("living_room", -90.0, 20.0)])
        self.assertEqual(zones.locate(45.0), "kitchen")
        self.assertEqual(zones.locate(-30.0), "living_room")
        self.assertEqual(zones.locate(None, "alsa_input.kitchen_mic"), "kitchen")

    def test_adaptive_baseline_learns_detects_anomaly_and_persists(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "baseline.json"
            base = acoustic_baseline.AdaptiveAcousticBaseline(store_path=path)
            now = 1700000000.0
            for i in range(25):
                r = base.observe(0.01 + (i % 3) * 0.0005, 0.12, 600.0, 0.3, room="living_room", now=now + i * 3.0)
            self.assertTrue(r.ready)
            self.assertFalse(r.anomalous)
            spike = base.observe(0.65, 0.65, 3800.0, 2.5, room="living_room", now=now + 100.0)
            self.assertTrue(spike.anomalous)
            self.assertGreater(spike.zscore, 3.2)
            self.assertTrue(path.is_file())
            reloaded = acoustic_baseline.AdaptiveAcousticBaseline(store_path=path)
            self.assertEqual(reloaded.snapshot()["ready_buckets"], 1)

    def test_neural_separator_onnx_and_commercial_license_gate(self) -> None:
        rng = np.random.default_rng(21)
        raw = (rng.standard_normal(4000) * 0.1).astype(np.float32)
        sep = neural_separator.NeuralSourceSeparator(session_override=FakeSeparatorOnnx(), license_id="apache-2.0")
        out = sep.separate(raw)
        self.assertEqual(out.mode, "neural_onnx")
        self.assertGreater(out.stems.speech_share, out.stems.media_share)
        with mock.patch.dict(os.environ, {"NUXIVA_COMMERCIAL": "1"}):
            nc_sep = neural_separator.NeuralSourceSeparator(session_override=FakeSeparatorOnnx(), license_id="cc-by-nc-sa")
            self.assertFalse(nc_sep.license_allowed())
            fallback = nc_sep.separate(raw)
            self.assertEqual(fallback.mode, "soft_mask")

    def test_playback_monitor_helpers(self) -> None:
        self.assertEqual(playback_monitor.parse_default_sink("alsa_output.pci.analog\n"), "alsa_output.pci.analog.monitor")
        self.assertEqual(playback_monitor.parse_default_sink("sink.monitor"), "sink.monitor")
        self.assertEqual(playback_monitor.parse_default_sink("@DEFAULT_SINK@"), "")
        cmd = playback_monitor.monitor_command(["env"], "sink.monitor", 25)
        self.assertIn("--device=sink.monitor", cmd)
        self.assertIn("--rate=16000", cmd)


class BusTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        hub = synapse_engine.SynapseCognitiveHub(store_path=Path(self._tmp.name) / "s.json")
        self.bus = audio_bus.MultiStemAudioBus(hub=hub)

    def tearDown(self) -> None:
        self._tmp.cleanup()

    def test_tv_alarm_with_reference_is_suppressed_from_first_window(self) -> None:
        rng = np.random.default_rng(9)
        ref = _tone(3000.0, 0.5) + (rng.standard_normal(8000) * 0.01).astype(np.float32)
        out = self.bus.process_frame(_echo_of(ref), reference=ref, now=10.0)
        self.assertIn("smoke_alarm", out["suppressed_by_media"])
        self.assertEqual([e["event"] for e in out["ambient_events"]], [])
        self.assertGreaterEqual(out["echo"]["reference_coherence"], 0.35)

    def test_real_alarm_during_tv_music_still_alerts(self) -> None:
        rng = np.random.default_rng(11)
        music = (rng.standard_normal(8000) * 0.1).astype(np.float32)
        mic = _echo_of(music, 0.3) + _tone(3000.0, 0.5)
        out = self.bus.process_frame(mic, reference=music, now=20.0)
        self.assertEqual(out["suppressed_by_media"], [])
        self.assertIn("smoke_alarm", [e["event"] for e in out["ambient_events"]])
        self.assertEqual(out["synapse"]["route"], "immediate_safety")

    def test_static_direction_suppresses_and_novel_direction_alerts(self) -> None:
        self.bus._static = spatial.StaticSourceMap(static_after_s=1.0)
        rng = np.random.default_rng(13)
        noise = (rng.standard_normal(8000) * 0.05).astype(np.float32)
        tv_pair = [noise, np.roll(noise, 2)]
        for i in range(4):
            self.bus.process_frame(noise, channels=tv_pair, now=100.0 + i)
        tv_alarm = _tone(3000.0, 0.5) + (np.random.default_rng(17).standard_normal(8000) * 0.03).astype(np.float32)
        static = self.bus.process_frame(tv_alarm, channels=[tv_alarm, np.roll(tv_alarm, 2)], now=110.0)
        self.assertEqual(static["direction"]["class"], "static_source")
        self.assertIn("smoke_alarm", static["suppressed_by_media"])
        real = self.bus.process_frame(tv_alarm, channels=[tv_alarm, np.roll(tv_alarm, -2)], now=120.0)
        self.assertEqual(real["direction"]["class"], "novel_direction")
        self.assertIn("smoke_alarm", [e["event"] for e in real["ambient_events"]])

    def test_av_fusion_lip_sync_spoof_and_tv_boost(self) -> None:
        store = av_fusion.VisualContextStore(ttl_s=4.0)
        ctx = store.update({"tv_on": True, "tv_azimuth_deg": 25.0, "room": "living_room", "speaker_visible": True, "lips_moving": False}, now=10.0)
        verdict = av_fusion.fuse(0.6, 0.1, "novel_direction", 20.0, ctx)
        self.assertEqual(verdict.lip_sync, "spoof_suspect")
        self.assertEqual(verdict.media_boost, 0.35)
        ctx_live = store.update({"tv_on": False, "room": "living_room", "speaker_visible": True, "lips_moving": True, "liveness_ok": True}, now=11.0)
        self.assertEqual(av_fusion.fuse(0.6, 0.0, "novel_direction", 0.0, ctx_live).lip_sync, "confirmed")
        self.assertIsNone(store.current(now=20.0))

    def test_shared_backbone_multi_head_onnx(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            labels = Path(tmp) / "class_map.csv"
            labels.write_text('index,mid,display_name\n2,/m/x,"Siren"\n4,/m/y,"Speech"\n5,/m/z,"Music"\n', encoding="utf-8")
            head = acoustic_backbone.OnnxEventHead(lambda: FakeOnnx(), str(labels))
            bb = acoustic_backbone.SharedAcousticBackbone(head)
            out = bb.analyze(np.zeros(16000, dtype=np.float32))
            self.assertEqual(out.mode, "onnx_audioset")
            self.assertEqual([e["event"] for e in out.events], ["siren_detected"])
            self.assertGreaterEqual(out.speech_prob, 0.7)
            self.assertGreaterEqual(out.media_prob, 0.6)


class LiveTests(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        hub = synapse_engine.SynapseCognitiveHub(store_path=Path(self._tmp.name) / "s.json")
        self.tap = live_sound.LiveSoundTap(audio_bus.MultiStemAudioBus(hub=hub))
        live_sound.reference = live_sound.PlaybackReference()
        av_fusion.visual_store.clear()

    def tearDown(self) -> None:
        av_fusion.visual_store.clear()
        self._tmp.cleanup()

    async def _stream(self, session: FakeSession, mic: np.ndarray, start: float) -> None:
        for i in range(0, mic.size - 479, 480):
            frame = mic[i:i + 480]
            self.tap.push(session, frame, frame, False, start + i / SR)
            await asyncio.sleep(0)
            if self.tap._tasks:
                await asyncio.gather(*list(self.tap._tasks))

    def test_live_alarm_is_announced_once_with_telemetry(self) -> None:
        session = FakeSession()
        av_fusion.visual_store.update({"room": "kitchen", "tv_on": False, "speaker_visible": False}, now=1000.0)
        asyncio.run(self._stream(session, _tone(3000.0, 2.0), 1000.0))
        events = [e for e in session.sent if e["type"] == "ambient_event"]
        self.assertEqual([e["event"] for e in events], ["smoke_alarm"])
        self.assertTrue(events[0]["p0"])
        status = self.tap.status()
        self.assertIn("baseline", status)
        self.assertIn("av_fusion", status)
        self.assertEqual(status["av_fusion"]["room"], "kitchen")
        self.assertEqual(self.tap.stats["errors"], 0)

    def test_live_tv_alarm_with_playback_reference_stays_silent(self) -> None:
        session = FakeSession()
        ref = _tone(3000.0, 2.0)
        asyncio.run(self._stream_with_reference(session, ref))
        self.assertEqual([e for e in session.sent if e["type"] == "ambient_event"], [])
        self.assertGreater(self.tap.stats["suppressed"], 0)

    async def _stream_with_reference(self, session: FakeSession, ref: np.ndarray) -> None:
        mic = _echo_of(ref)
        for i in range(0, mic.size - 479, 480):
            live_sound.reference.push((ref[i:i + 480] * 32767).astype("<i2").tobytes())
            frame = mic[i:i + 480]
            self.tap.push(session, frame, frame, False, 2000.0 + i / SR)
            await asyncio.sleep(0)
            if self.tap._tasks:
                await asyncio.gather(*list(self.tap._tasks))

    def test_reference_message_validation(self) -> None:
        ref = live_sound.PlaybackReference()
        good = base64.b64encode((np.ones(160) * 1000).astype("<i2").tobytes()).decode()
        self.assertEqual(ref.push_message({"pcm": good}), 160)
        self.assertEqual(ref.push_message({"pcm": "!!not-base64!!"}), 0)
        self.assertEqual(ref.push_message({"pcm": "A" * (live_sound.REFERENCE_MAX_B64 + 4)}), 0)
        self.assertEqual(ref.push_message({"pcm": 5}), 0)

    def test_channels_adapter_needs_two_equal_feeds(self) -> None:
        session = FakeSession()
        self.assertIsNone(live_sound._channels(session))
        noise = np.random.default_rng(1).standard_normal(8000).astype(np.float32) * 0.1
        session.channels = FakeChannels(noise, noise)
        rows = live_sound._channels(session)
        self.assertIsNotNone(rows)
        self.assertEqual(len(rows), 2)
        self.assertEqual(live_sound._active_source_name(session), "kitchen_mic")


if __name__ == "__main__":
    unittest.main()
