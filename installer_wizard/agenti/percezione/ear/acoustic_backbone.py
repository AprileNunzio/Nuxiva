from __future__ import annotations

import csv
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

SAMPLE_RATE = 16000
N_FFT = 512
MEL_BANDS = 32
LABELS_ENV = "NUXIVA_EAR_EVENT_LABELS"
MODEL_MIN_SAMPLES = 15600
ONNX_THRESHOLD = 0.35
LABEL_EVENTS = {
    "siren": "siren_detected",
    "emergency vehicle": "siren_detected",
    "civil defense siren": "siren_detected",
    "baby cry, infant cry": "crying_detected",
    "crying, sobbing": "crying_detected",
    "gunshot, gunfire": "gunshot_or_bang",
    "shatter": "glass_break",
    "smoke detector, smoke alarm": "smoke_alarm",
    "fire alarm": "smoke_alarm",
}


def _mel_filterbank() -> np.ndarray:
    def hz_to_mel(hz: np.ndarray) -> np.ndarray:
        return 2595.0 * np.log10(1.0 + hz / 700.0)

    def mel_to_hz(mel: np.ndarray) -> np.ndarray:
        return 700.0 * (10.0 ** (mel / 2595.0) - 1.0)

    edges = mel_to_hz(np.linspace(hz_to_mel(np.array(50.0)), hz_to_mel(np.array(SAMPLE_RATE / 2.0)), MEL_BANDS + 2))
    freqs = np.fft.rfftfreq(N_FFT, 1.0 / SAMPLE_RATE)
    bank = np.zeros((MEL_BANDS, freqs.size), dtype=np.float32)
    for i in range(MEL_BANDS):
        lo, mid, hi = edges[i], edges[i + 1], edges[i + 2]
        rising = (freqs - lo) / max(mid - lo, 1e-9)
        falling = (hi - freqs) / max(hi - mid, 1e-9)
        bank[i] = np.clip(np.minimum(rising, falling), 0.0, None)
    return bank


_BANK = _mel_filterbank()


@dataclass(frozen=True, slots=True)
class Embedding:
    mel: np.ndarray
    flatness: float
    centroid_hz: float
    modulation: float
    energy: float


@dataclass(frozen=True, slots=True)
class SceneReading:
    label: str
    confidence: float


def encode(audio: np.ndarray) -> Embedding:
    x = np.nan_to_num(np.asarray(audio, dtype=np.float32).reshape(-1))
    if x.size < N_FFT:
        return Embedding(np.zeros(MEL_BANDS, dtype=np.float32), 0.0, 0.0, 0.0, 0.0)
    count = (x.size - N_FFT) // (N_FFT // 2) + 1
    index = np.arange(N_FFT)[None, :] + (N_FFT // 2) * np.arange(count)[:, None]
    spec = np.abs(np.fft.rfft(x[index] * np.hanning(N_FFT)[None, :], axis=1)) ** 2
    mel = np.log1p(spec @ _BANK.T)
    mean_spec = spec.mean(axis=0) + 1e-12
    flatness = float(np.exp(np.mean(np.log(mean_spec))) / np.mean(mean_spec))
    freqs = np.fft.rfftfreq(N_FFT, 1.0 / SAMPLE_RATE)
    centroid = float(np.sum(freqs * mean_spec) / np.sum(mean_spec))
    envelope = np.sqrt(spec.sum(axis=1)) + 1e-9
    modulation = float(np.std(envelope) / np.mean(envelope))
    return Embedding(mel.mean(axis=0), flatness, centroid, modulation, float(np.sqrt(np.mean(x * x))))


def scene_head(embedding: Embedding) -> SceneReading:
    if embedding.energy < 0.003:
        return SceneReading("quiet", 0.9)
    if embedding.modulation > 0.9 and embedding.flatness < 0.2:
        return SceneReading("speech_like", min(0.95, 0.5 + embedding.modulation / 4.0))
    if embedding.flatness < 0.08 and embedding.modulation < 0.5:
        return SceneReading("tonal_or_music", min(0.95, 0.6 + (0.1 - embedding.flatness)))
    if embedding.flatness > 0.35:
        return SceneReading("noisy", min(0.9, 0.5 + embedding.flatness / 2.0))
    return SceneReading("mixed", 0.5)


class OnnxEventHead:
    def __init__(self, session_provider: Any, labels_path: str | None = None) -> None:
        self._provider = session_provider
        self._labels_path = labels_path if labels_path is not None else os.environ.get(LABELS_ENV, "").strip()
        self._index: dict[int, str] | None = None

    def ready(self) -> bool:
        return self._provider() is not None and bool(self._events())

    def _events(self) -> dict[int, str]:
        if self._index is not None:
            return self._index
        index: dict[int, str] = {}
        path = Path(self._labels_path) if self._labels_path else None
        if path is not None and path.is_file():
            with path.open(encoding="utf-8", newline="") as handle:
                for row in csv.DictReader(handle):
                    name = str(row.get("display_name", "")).strip().strip('"').lower()
                    event = LABEL_EVENTS.get(name)
                    if event is not None and str(row.get("index", "")).isdigit():
                        index[int(row["index"])] = event
        self._index = index
        return index

    def classify(self, audio: np.ndarray) -> list[dict[str, Any]]:
        session = self._provider()
        events = self._events()
        wave = np.nan_to_num(np.asarray(audio, dtype=np.float32).reshape(-1))
        if session is None or not events or wave.size < MODEL_MIN_SAMPLES:
            return []
        scores = np.asarray(session.run(None, {session.get_inputs()[0].name: wave})[0], dtype=np.float32)
        peak = scores.reshape(-1, scores.shape[-1]).max(axis=0)
        best: dict[str, float] = {}
        for idx, event in events.items():
            if idx < peak.size:
                best[event] = max(best.get(event, 0.0), float(peak[idx]))
        return [{"event": e, "confidence": round(min(0.99, s), 3), "p0": e != "crying_detected", "source": "onnx"}
                for e, s in best.items() if s >= ONNX_THRESHOLD]
