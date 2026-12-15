from __future__ import annotations

import os
import threading
from typing import Any

import numpy as np

import isolator

AMBIENT_MODEL_ENV = "NUXIVA_EAR_AMBIENT_MODEL"
SAMPLE_RATE = 16000
P0_EVENTS = frozenset({"smoke_alarm", "glass_break", "gunshot_or_bang", "siren_detected"})


class AmbientAcousticClassifier:
    def __init__(self) -> None:
        self._sess = None
        self._tried = False
        self._lock = threading.Lock()

    def _load(self):
        with self._lock:
            if self._tried:
                return self._sess
            self._tried = True
            raw = os.environ.get(AMBIENT_MODEL_ENV, "").strip()
            if not raw:
                return None
            try:
                import onnxruntime as ort
                path = isolator.validate_onnx_path(raw)
                so = ort.SessionOptions()
                so.intra_op_num_threads = 1
                self._sess = ort.InferenceSession(str(path), so, providers=["CPUExecutionProvider"])
                return self._sess
            except (ImportError, OSError, RuntimeError, ValueError):
                self._sess = None
                return None

    def session(self):
        return self._load()

    @property
    def onnx_ready(self) -> bool:
        return self._load() is not None

    def classify(self, audio: np.ndarray, is_night: bool = False) -> list[dict[str, Any]]:
        arr = np.asarray(audio, dtype=np.float32).reshape(-1)
        if arr.size < 4000:
            return []
        rms = float(np.sqrt(np.mean(arr * arr)))
        if rms < 0.002:
            return []
        events: list[dict[str, Any]] = []
        spec = np.abs(np.fft.rfft(arr * np.hanning(arr.size)))
        freqs = np.fft.rfftfreq(arr.size, d=1.0 / SAMPLE_RATE)
        total_energy = float(np.sum(spec * spec)) + 1e-12

        low_mask = (freqs >= 40.0) & (freqs <= 190.0)
        siren_mask = (freqs >= 600.0) & (freqs <= 1650.0)
        cry_mask = (freqs >= 350.0) & (freqs <= 1150.0)
        high_mask = (freqs >= 2800.0) & (freqs <= 6500.0)
        alarm_mask = (freqs >= 2400.0) & (freqs <= 3600.0)

        low_ratio = float(np.sum(spec[low_mask] ** 2)) / total_energy
        siren_ratio = float(np.sum(spec[siren_mask] ** 2)) / total_energy
        cry_ratio = float(np.sum(spec[cry_mask] ** 2)) / total_energy
        high_ratio = float(np.sum(spec[high_mask] ** 2)) / total_energy
        alarm_ratio = float(np.sum(spec[alarm_mask] ** 2)) / total_energy

        half = arr.size // 2
        rms_first = float(np.sqrt(np.mean(arr[:half] ** 2))) + 1e-6
        rms_second = float(np.sqrt(np.mean(arr[half:] ** 2))) + 1e-6
        crest = float(np.max(np.abs(arr))) / (rms + 1e-6)

        if low_ratio >= 0.55 and rms_second > rms_first * 1.18:
            conf = min(0.95, 0.55 + 0.35 * low_ratio)
            events.append({"event": "car_approaching", "confidence": round(conf, 3), "p0": False})

        if alarm_ratio >= 0.68 and crest < 4.2:
            conf = min(0.97, 0.60 + 0.35 * alarm_ratio)
            events.append({"event": "smoke_alarm", "confidence": round(conf, 3), "p0": True})

        if high_ratio >= 0.62 and crest >= 5.8 and low_ratio < 0.15:
            conf = min(0.96, 0.58 + 0.35 * high_ratio)
            events.append({"event": "glass_break", "confidence": round(conf, 3), "p0": True})

        if crest >= 9.5 and low_ratio >= 0.20:
            conf = min(0.97, 0.65 + 0.025 * min(12.0, crest))
            events.append({"event": "gunshot_or_bang", "confidence": round(conf, 3), "p0": True})

        if siren_ratio >= 0.72 and crest < 3.6 and rms >= 0.04:
            chunks = np.array_split(arr, 4)
            centroids = []
            for ch in chunks:
                cs = np.abs(np.fft.rfft(ch * np.hanning(ch.size)))
                cf = np.fft.rfftfreq(ch.size, d=1.0 / SAMPLE_RATE)
                centroids.append(float(np.sum(cf * cs) / (np.sum(cs) + 1e-9)))
            if max(centroids) - min(centroids) >= 140.0:
                events.append({"event": "siren_detected", "confidence": round(min(0.95, 0.62 + 0.30 * siren_ratio), 3), "p0": True})

        if cry_ratio >= 0.64 and 3.6 <= crest <= 6.2 and rms_second >= 0.02:
            events.append({"event": "crying_detected", "confidence": round(min(0.88, 0.50 + 0.30 * cry_ratio), 3), "p0": False})

        if is_night and low_ratio >= 0.35 and 3.5 <= crest <= 6.2 and rms_second >= 0.008:
            events.append({"event": "footsteps_night", "confidence": 0.72, "p0": False})

        return events


ambient_classifier = AmbientAcousticClassifier()
