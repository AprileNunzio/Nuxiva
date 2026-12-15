from __future__ import annotations

import threading
import time
from collections import deque
from typing import Any

import numpy as np

import acoustic_backbone
import acoustic_baseline
import ambient_events
import av_fusion
import echo_canceller
import neural_separator
import spatial
import synapse_engine

SAMPLE_RATE = 16000
ROLLING_SECONDS = 4
MEDIA_SUPPRESS_SCORE = 0.6
MIN_ERLE_DB = 6.0
ACTIVE_RMS = 0.004
REF_CORR_MIN = 0.35
REF_MAX_LAG = 2400
NOVEL_BOOST = 0.03
MEDIA_SUPPRESSED_EVENTS = frozenset({
    "smoke_alarm",
    "glass_break",
    "gunshot_or_bang",
    "siren_detected",
    "crying_detected",
})


def _rms(x: np.ndarray) -> float:
    return float(np.sqrt(np.mean(x * x))) if x.size else 0.0


def _coherence(mic: np.ndarray, ref: np.ndarray) -> float:
    energy = float(np.sqrt(np.sum(mic * mic) * np.sum(ref * ref)))
    if energy < 1e-9:
        return 0.0
    n = 1 << (mic.size + REF_MAX_LAG).bit_length()
    corr = np.fft.irfft(np.fft.rfft(mic, n) * np.conj(np.fft.rfft(ref, n)), n)
    window = np.concatenate([corr[:REF_MAX_LAG], corr[-REF_MAX_LAG:]])
    return float(np.max(np.abs(window)) / energy)


class MultiStemAudioBus:
    def __init__(
        self,
        hub: synapse_engine.SynapseCognitiveHub | None = None,
        classifier: ambient_events.AmbientAcousticClassifier | None = None,
        doa: spatial.GccPhatDoa | None = None,
        baseline: acoustic_baseline.AdaptiveAcousticBaseline | None = None,
        separator: neural_separator.NeuralSourceSeparator | None = None,
        zones: spatial.ZoneMapper | None = None,
    ) -> None:
        self._lock = threading.Lock()
        self._hub = hub or synapse_engine.synapse_hub
        self._classifier = classifier or ambient_events.ambient_classifier
        self._raw_ring: deque[np.ndarray] = deque(maxlen=ROLLING_SECONDS * 4)
        self._echo = echo_canceller.PartitionedEchoCanceller()
        self._doa = doa or spatial.GccPhatDoa()
        self._static = spatial.StaticSourceMap()
        self._beamformer = spatial.DelayAndSumBeamformer()
        self._zones = zones or spatial.ZoneMapper()
        self._baseline = baseline or acoustic_baseline.AdaptiveAcousticBaseline(store_path=None)
        self._separator = separator or neural_separator.neural_separator
        self._ref_corr = 0.0
        self._onnx = acoustic_backbone.OnnxEventHead(self._classifier_session)
        self._backbone = acoustic_backbone.SharedAcousticBackbone(self._onnx)

    def _classifier_session(self) -> Any:
        return self._classifier.session()

    def raw_snapshot(self) -> np.ndarray:
        with self._lock:
            if not self._raw_ring:
                return np.zeros(0, dtype=np.float32)
            return np.concatenate(list(self._raw_ring))

    def static_lags(self) -> list[int]:
        return self._static.static_lags()

    def reset_acoustics(self) -> None:
        with self._lock:
            self._echo.reset()
            self._static = spatial.StaticSourceMap()

    def process_frame(
        self,
        raw_pcm: np.ndarray,
        speech_stem: np.ndarray | None = None,
        is_media: bool = False,
        is_night: bool = False,
        current_activity: str = "idle",
        now: float | None = None,
        *,
        reference: np.ndarray | None = None,
        channels: list[np.ndarray] | None = None,
        visual: av_fusion.VisualContext | None = None,
        source_name: str = "",
    ) -> dict[str, Any]:
        now = now or time.time()
        raw = np.nan_to_num(np.asarray(raw_pcm, dtype=np.float32).reshape(-1))
        if raw.size == 0:
            return {"speech_stem": raw, "ambient_events": [], "suppressed_by_media": [], "synapse": None}
        with self._lock:
            self._raw_ring.append(raw.copy())
            echo_estimate, erle, echo_ratio = self._cancel_echo(raw, reference)
            bearing, direction, beamformed, nulled = self._locate_and_beamform(channels, raw, now)
        zone = self._zones.locate(None if bearing is None else bearing.azimuth_deg, source_name)
        speech_in = beamformed if (speech_stem is None and beamformed is not None) else (
            None if speech_stem is None else np.asarray(speech_stem, dtype=np.float32).reshape(-1)
        )
        sep = self._separator.separate(raw, speech_in, echo_estimate)
        stems = sep.stems
        bb = self._backbone.analyze(raw)
        base_media = max(
            1.0 if is_media else 0.0,
            echo_ratio if erle >= MIN_ERLE_DB else 0.0,
            1.0 if self._ref_corr >= REF_CORR_MIN else 0.0,
            0.8 if direction == "static_source" else 0.0,
            stems.media_share,
            bb.media_prob if bb.mode == "onnx_audioset" else 0.0,
        )
        av = av_fusion.fuse(stems.speech_share, base_media, direction,
                            None if bearing is None else bearing.azimuth_deg, visual)
        media_score = min(1.0, base_media + av.media_boost)
        room = av.room or (zone if zone != "unknown" else "default")
        base_reading = self._baseline.observe(
            bb.embedding.energy, bb.embedding.flatness, bb.embedding.centroid_hz, bb.embedding.modulation,
            room=room, now=now,
        )
        events, suppressed = self._detect(stems, nulled, bb, media_score, direction, is_night)
        report = self._reason(events, current_activity, now, zone, base_reading, av)
        return {
            "speech_stem": stems.speech if speech_in is not None else raw,
            "stems": {"speech": round(stems.speech_share, 4), "media": round(stems.media_share, 4),
                      "ambient": round(stems.ambient_share, 4)},
            "separator_mode": sep.mode,
            "backbone_mode": bb.mode,
            "ambient_residual_rms": round(_rms(stems.ambient), 5),
            "ambient_events": report["rows"],
            "suppressed_by_media": suppressed,
            "media_score": round(media_score, 3),
            "echo": {"erle_db": round(erle, 2), "ratio": round(echo_ratio, 3),
                     "reference_coherence": round(self._ref_corr, 3)},
            "direction": {"class": direction, "lag": None if bearing is None else bearing.lag_samples,
                          "azimuth_deg": None if bearing is None else bearing.azimuth_deg,
                          "zone": zone, "beamformed": beamformed is not None},
            "scene": {"label": bb.scene.label, "confidence": round(bb.scene.confidence, 3),
                      "speech_prob": bb.speech_prob, "media_prob": bb.media_prob},
            "baseline": {"bucket": base_reading.bucket, "samples": base_reading.samples,
                         "ready": base_reading.ready, "zscore": base_reading.zscore,
                         "anomalous": base_reading.anomalous},
            "av_fusion": {"active": av.active, "tv_on": av.tv_on, "lip_sync": av.lip_sync, "room": room},
            "synapse": report["synapse"],
        }

    def _cancel_echo(self, raw: np.ndarray, reference: np.ndarray | None) -> tuple[np.ndarray | None, float, float]:
        if reference is None:
            self._ref_corr = 0.0
            return None, 0.0, 0.0
        ref = np.nan_to_num(np.asarray(reference, dtype=np.float32).reshape(-1))
        size = min(raw.size, ref.size) // echo_canceller.BLOCK * echo_canceller.BLOCK
        if size == 0:
            self._ref_corr = 0.0
            return None, 0.0, 0.0
        self._ref_corr = _coherence(raw[:size], ref[:size])
        result = self._echo.process(raw[:size], ref[:size])
        echo = np.zeros(raw.size, dtype=np.float32)
        echo[:result.echo_estimate.size] = result.echo_estimate
        ratio = _rms(result.echo_estimate) / (_rms(raw[:size]) + 1e-9) if result.reference_active else 0.0
        return echo, result.erle_db, min(1.0, ratio)

    def _locate_and_beamform(
        self, channels: list[np.ndarray] | None, raw: np.ndarray, now: float,
    ) -> tuple[Any, str, np.ndarray | None, np.ndarray | None]:
        if not channels or len(channels) < 2:
            return None, "unknown", None, None
        bearing = self._doa.estimate(channels[0], channels[1])
        self._static.observe(bearing, _rms(raw) >= ACTIVE_RMS, now, raw.size / SAMPLE_RATE)
        direction = self._static.classify(bearing)
        beamformed = self._beamformer.steer(channels, bearing.lag_samples) if bearing.reliable else None
        lags = self._static.static_lags()
        nulled = self._beamformer.null_static(channels, lags[0]) if lags else None
        return bearing, direction, beamformed, nulled

    def _detect(
        self,
        stems: Any,
        nulled: np.ndarray | None,
        bb: acoustic_backbone.MultiHeadOutput,
        media_score: float,
        direction: str,
        is_night: bool,
    ) -> tuple[dict[str, dict[str, Any]], list[str]]:
        classify = self._classifier.classify
        ambient = {e["event"]: e for e in classify(stems.ambient, is_night=is_night)}
        on_media = {e["event"] for e in classify(stems.media, is_night=is_night)} if stems.media_share > 0.05 else set()
        merged: dict[str, dict[str, Any]] = {}
        streams = [stems.raw, stems.ambient] + ([nulled] if nulled is not None else [])
        for stream in streams:
            for ev in classify(stream, is_night=is_night):
                name = str(ev["event"])
                if name not in merged or float(ev["confidence"]) > float(merged[name]["confidence"]):
                    merged[name] = dict(ev)
        for ev in bb.events:
            name = str(ev["event"])
            if name not in merged or float(ev["confidence"]) > float(merged[name]["confidence"]):
                merged[name] = dict(ev)
        suppressed: list[str] = []
        for name in list(merged):
            attributed = name in on_media and name not in ambient
            if name in MEDIA_SUPPRESSED_EVENTS and (media_score >= MEDIA_SUPPRESS_SCORE or attributed):
                suppressed.append(name)
                del merged[name]
            elif direction == "novel_direction":
                merged[name]["confidence"] = round(min(0.99, float(merged[name]["confidence"]) + NOVEL_BOOST), 3)
        return merged, suppressed

    def _reason(
        self,
        events: dict[str, dict[str, Any]],
        activity: str,
        now: float,
        zone: str,
        baseline: acoustic_baseline.BaselineReading,
        av: av_fusion.FusionVerdict,
    ) -> dict[str, Any]:
        rows: list[dict[str, Any]] = []
        facts: dict[str, str] = {}
        for name, ev in events.items():
            truth = self._hub.debounce_event(name, float(ev["confidence"]), now, bool(ev.get("p0")))
            rows.append({**ev, "debounced_truth": truth})
            if truth == "true":
                facts[name] = "true"
                if name in ambient_events.P0_EVENTS:
                    facts["is_environment_in_danger"] = "true"
        if baseline.anomalous:
            facts["acoustic_baseline_anomaly"] = "true"
        if av.lip_sync == "spoof_suspect":
            facts["av_spoof_suspect"] = "true"
        elif av.lip_sync == "confirmed":
            facts["av_lip_sync_confirmed"] = "true"
        if facts and zone != "unknown":
            facts["sound_zone"] = zone
        synapse = None
        if facts:
            novelty = 0.65 if baseline.anomalous else 0.25
            synapse = self._hub.evaluate_predictive(
                facts=facts, details={"zone": zone, "baseline_z": baseline.zscore},
                current_activity=activity, novelty_score=novelty,
            )
        return {"rows": rows, "synapse": synapse}


audio_bus = MultiStemAudioBus()
