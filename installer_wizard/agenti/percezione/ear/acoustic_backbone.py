from __future__ import annotations

import csv
import os
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

import isolator

SAMPLE_RATE = 16000
N_FFT = 512
MEL_BANDS = 32
LABELS_ENV = "NUXIVA_EAR_EVENT_LABELS"
LICENSE_ENV = "NUXIVA_EAR_BACKBONE_LICENSE"
COMMERCIAL_LICENSES = frozenset({"apache-2.0", "mit", "bsd-2-clause", "bsd-3-clause", "isc"})
MODEL_MIN_SAMPLES = 15600
ONNX_THRESHOLD = 0.35
LABEL_EVENTS = {
    "siren": "siren_detected",
    "emergency vehicle": "siren_detected",
    "civil defense siren": "siren_detected",
    "police car (siren)": "siren_detected",
    "ambulance (siren)": "siren_detected",
    "fire engine, fire truck (siren)": "siren_detected",
    "baby cry, infant cry": "crying_detected",
    "crying, sobbing": "crying_detected",
    "gunshot, gunfire": "gunshot_or_bang",
    "explosion": "gunshot_or_bang",
    "shatter": "glass_break",
    "glass": "glass_break",
    "smoke detector, smoke alarm": "smoke_alarm",
    "fire alarm": "smoke_alarm",
    "footsteps": "footsteps_night",
    "vehicle": "car_approaching",
}
SPEECH_LABELS = frozenset({"speech", "conversation", "narration, monologue", "child speech, kid speaking"})
MEDIA_LABELS = frozenset({"music", "television", "radio", "singing", "musical instrument", "video game music"})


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


@dataclass(frozen=True, slots=True)
class MultiHeadOutput:
    embedding: Embedding
    scene: SceneReading
    speech_prob: float
    media_prob: float
    events: list[dict[str, Any]]
    mode: str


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
    def __init__(self, session_provider: Any, labels_path: str | None = None, license_id: str | None = None) -> None:
        self._provider = session_provider
        self._labels_path = labels_path if labels_path is not None else os.environ.get(LABELS_ENV, "").strip()
        self._license = (license_id if license_id is not None else os.environ.get(LICENSE_ENV, "apache-2.0")).strip().lower()
        self._index: dict[int, str] | None = None
        self._speech_ids: list[int] = []
        self._media_ids: list[int] = []

    def license_allowed(self) -> bool:
        return self._license in COMMERCIAL_LICENSES or not isolator._is_commercial()

    def ready(self) -> bool:
        return self.license_allowed() and self._provider() is not None and bool(self._events())

    def _events(self) -> dict[int, str]:
        if self._index is not None:
            return self._index
        index: dict[int, str] = {}
        speech_ids: list[int] = []
        media_ids: list[int] = []
        path = Path(self._labels_path) if self._labels_path else None
        if path is not None and path.is_file():
            with path.open(encoding="utf-8", newline="") as handle:
                for row in csv.DictReader(handle):
                    if not str(row.get("index", "")).isdigit():
                        continue
                    idx = int(row["index"])
                    name = str(row.get("display_name", "")).strip().strip('"').lower()
                    event = LABEL_EVENTS.get(name)
                    if event is not None:
                        index[idx] = event
                    if name in SPEECH_LABELS:
                        speech_ids.append(idx)
                    if name in MEDIA_LABELS:
                        media_ids.append(idx)
        self._index = index
        self._speech_ids = speech_ids
        self._media_ids = media_ids
        return index

    def infer_heads(self, audio: np.ndarray) -> tuple[float, float, list[dict[str, Any]]]:
        if not self.license_allowed():
            return 0.0, 0.0, []
        session = self._provider()
        events = self._events()
        wave = np.nan_to_num(np.asarray(audio, dtype=np.float32).reshape(-1))
        if session is None or not events or wave.size < MODEL_MIN_SAMPLES:
            return 0.0, 0.0, []
        scores = np.asarray(session.run(None, {session.get_inputs()[0].name: wave})[0], dtype=np.float32)
        peak = scores.reshape(-1, scores.shape[-1]).max(axis=0)
        speech_prob = max((float(peak[i]) for i in self._speech_ids if i < peak.size), default=0.0)
        media_prob = max((float(peak[i]) for i in self._media_ids if i < peak.size), default=0.0)
        best: dict[str, float] = {}
        for idx, event in events.items():
            if idx < peak.size:
                best[event] = max(best.get(event, 0.0), float(peak[idx]))
        rows = [{"event": e, "confidence": round(min(0.99, s), 3), "p0": e != "crying_detected", "source": "onnx"}
                for e, s in best.items() if s >= ONNX_THRESHOLD]
        return min(1.0, speech_prob), min(1.0, media_prob), rows

    def classify(self, audio: np.ndarray) -> list[dict[str, Any]]:
        _, _, rows = self.infer_heads(audio)
        return rows


class SharedAcousticBackbone:
    def __init__(self, onnx_head: OnnxEventHead) -> None:
        self._onnx = onnx_head

    def analyze(self, audio: np.ndarray) -> MultiHeadOutput:
        emb = encode(audio)
        scene = scene_head(emb)
        if self._onnx.ready():
            speech_prob, media_prob, events = self._onnx.infer_heads(audio)
            return MultiHeadOutput(emb, scene, round(speech_prob, 3), round(media_prob, 3), events, "onnx_audioset")
        speech_prob = scene.confidence if scene.label == "speech_like" else 0.15 if scene.label == "mixed" else 0.0
        media_prob = scene.confidence if scene.label == "tonal_or_music" else 0.0
        return MultiHeadOutput(emb, scene, round(speech_prob, 3), round(media_prob, 3), [], "dsp_shared")
