from __future__ import annotations

import threading
import time
from collections import deque
from typing import Any

import numpy as np

import ambient_events
import synapse_engine

SAMPLE_RATE = 16000
ROLLING_SECONDS = 4
MEDIA_SUPPRESSED_EVENTS = frozenset({
    "smoke_alarm",
    "glass_break",
    "gunshot_or_bang",
    "siren_detected",
    "crying_detected",
})


class MultiStemAudioBus:
    def __init__(self, hub: synapse_engine.SynapseCognitiveHub | None = None) -> None:
        self._lock = threading.Lock()
        self._hub = hub or synapse_engine.synapse_hub
        self._raw_ring: deque[np.ndarray] = deque(maxlen=ROLLING_SECONDS * 4)

    def raw_snapshot(self) -> np.ndarray:
        with self._lock:
            if not self._raw_ring:
                return np.zeros(0, dtype=np.float32)
            return np.concatenate(list(self._raw_ring))

    def process_frame(
        self,
        raw_pcm: np.ndarray,
        speech_stem: np.ndarray | None = None,
        is_media: bool = False,
        is_night: bool = False,
        current_activity: str = "idle",
        now: float | None = None,
    ) -> dict[str, Any]:
        now = now or time.time()
        raw = np.asarray(raw_pcm, dtype=np.float32).reshape(-1)
        if raw.size == 0:
            return {"speech_stem": raw, "ambient_events": [], "suppressed_by_media": [], "synapse": None}

        with self._lock:
            self._raw_ring.append(raw.copy())

        clean_speech = raw if speech_stem is None else np.asarray(speech_stem, dtype=np.float32).reshape(-1)
        if clean_speech.size == raw.size and speech_stem is not None:
            residual = raw - clean_speech
        else:
            residual = raw

        merged: dict[str, dict[str, Any]] = {}
        for stream in (raw, residual):
            for ev in ambient_events.ambient_classifier.classify(stream, is_night=is_night):
                name = str(ev["event"])
                prev = merged.get(name)
                if prev is None or float(ev["confidence"]) > float(prev["confidence"]):
                    merged[name] = ev

        active_events: list[dict[str, Any]] = []
        suppressed_media: list[str] = []
        facts: dict[str, str] = {}

        for name, ev in merged.items():
            if is_media and name in MEDIA_SUPPRESSED_EVENTS:
                suppressed_media.append(name)
                continue
            truth = self._hub.debounce_event(name, float(ev["confidence"]), now, bool(ev.get("p0")))
            row = {**ev, "debounced_truth": truth}
            active_events.append(row)
            if truth == "true":
                facts[name] = "true"
                if name in ambient_events.P0_EVENTS:
                    facts["is_environment_in_danger"] = "true"

        synapse_report = None
        if facts:
            synapse_report = self._hub.evaluate_predictive(
                facts=facts,
                details={},
                current_activity=current_activity,
                novelty_score=0.25,
            )

        return {
            "speech_stem": clean_speech,
            "ambient_residual_rms": round(float(np.sqrt(np.mean(residual * residual))), 5),
            "ambient_events": active_events,
            "suppressed_by_media": suppressed_media,
            "synapse": synapse_report,
        }


audio_bus = MultiStemAudioBus()
