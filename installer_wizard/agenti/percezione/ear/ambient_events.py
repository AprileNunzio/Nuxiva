from __future__ import annotations

import os
import threading
from typing import Any

import numpy as np

import isolator

AMBIENT_MODEL_ENV = "NUXIVA_EAR_AMBIENT_MODEL"
SAMPLE_RATE = 16000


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
        high_mask = (freqs >= 2800.0) & (freqs <= 6500.0)
        alarm_mask = (freqs >= 2400.0) & (freqs <= 3600.0)

        low_ratio = float(np.sum(spec[low_mask] ** 2)) / total_energy
        high_ratio = float(np.sum(spec[high_mask] ** 2)) / total_energy
        alarm_ratio = float(np.sum(spec[alarm_mask] ** 2)) / total_energy

        half = arr.size // 2
        rms_first = float(np.sqrt(np.mean(arr[:half] ** 2))) + 1e-6
        rms_second = float(np.sqrt(np.mean(arr[half:] ** 2))) + 1e-6
        crest = float(np.max(np.abs(arr))) / (rms + 1e-6)

        if low_ratio >= 0.55 and rms_second > rms_first * 1.18:
            conf = min(0.95, 0.55 + 0.35 * low_ratio)
            events.append({"event": "car_approaching", "confidence": round(conf, 3)})

        if alarm_ratio >= 0.68 and crest < 4.2:
            conf = min(0.97, 0.60 + 0.35 * alarm_ratio)
            events.append({"event": "smoke_alarm", "confidence": round(conf, 3)})

        if high_ratio >= 0.62 and crest >= 6.5:
            conf = min(0.96, 0.58 + 0.35 * high_ratio)
            events.append({"event": "glass_break", "confidence": round(conf, 3)})

        if is_night and low_ratio >= 0.35 and 3.5 <= crest <= 6.2 and rms_second >= 0.008:
            events.append({"event": "footsteps_night", "confidence": 0.72})

        return events


ambient_classifier = AmbientAcousticClassifier()
