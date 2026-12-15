from __future__ import annotations

import os
import threading
from dataclasses import dataclass
from typing import Any

import numpy as np

import isolator
import stem_masks

MODEL_ENV = "NUXIVA_EAR_SEPARATOR_MODEL"
SHA256_ENV = "NUXIVA_EAR_SEPARATOR_SHA256"
LICENSE_ENV = "NUXIVA_EAR_SEPARATOR_LICENSE"
COMMERCIAL_LICENSES = frozenset({"apache-2.0", "mit", "bsd-2-clause", "bsd-3-clause", "isc"})


@dataclass(frozen=True, slots=True)
class SeparationOutput:
    stems: stem_masks.StemSet
    mode: str
    license_id: str


class NeuralSourceSeparator:
    def __init__(self, session_override: Any = None, license_id: str | None = None) -> None:
        self._lock = threading.Lock()
        self._sess = session_override
        self._tried = session_override is not None
        self._license = (license_id if license_id is not None else os.environ.get(LICENSE_ENV, "apache-2.0")).strip().lower()

    def license_allowed(self) -> bool:
        if self._license in COMMERCIAL_LICENSES:
            return True
        return not isolator._is_commercial()

    def _load(self) -> Any:
        with self._lock:
            if self._tried:
                return self._sess
            self._tried = True
            if not self.license_allowed():
                return None
            raw = os.environ.get(MODEL_ENV, "").strip()
            if not raw:
                return None
            expected = os.environ.get(SHA256_ENV, "").strip()
            try:
                import onnxruntime as ort
                path = isolator.validate_onnx_path(raw, expected_sha256=expected)
                so = ort.SessionOptions()
                so.intra_op_num_threads = 1
                self._sess = ort.InferenceSession(str(path), so, providers=["CPUExecutionProvider"])
                return self._sess
            except (ImportError, OSError, RuntimeError, ValueError):
                self._sess = None
                return None

    @property
    def ready(self) -> bool:
        return self.license_allowed() and self._load() is not None

    def separate(
        self,
        raw: np.ndarray,
        speech_hint: np.ndarray | None = None,
        media_hint: np.ndarray | None = None,
    ) -> SeparationOutput:
        mix = np.nan_to_num(np.asarray(raw, dtype=np.float32).reshape(-1))
        sess = self._load() if self.license_allowed() else None
        if sess is None or mix.size < 256:
            return SeparationOutput(stem_masks.split_stems(mix, speech_hint, media_hint), "soft_mask", self._license)
        try:
            inp_name = sess.get_inputs()[0].name
            shape = sess.get_inputs()[0].shape
            tensor = mix[None, :] if shape and len(shape) >= 2 else mix
            out = np.asarray(sess.run(None, {inp_name: tensor})[0], dtype=np.float32)
            if out.ndim == 3:
                out = out[0]
            if out.ndim == 2 and out.shape[0] >= 2:
                est_speech = out[0, :mix.size]
                est_media = out[1, :mix.size] if out.shape[0] >= 3 else media_hint
                stems = stem_masks.split_stems(mix, est_speech, est_media)
                return SeparationOutput(stems, "neural_onnx", self._license)
        except (RuntimeError, ValueError, TypeError):
            pass
        return SeparationOutput(stem_masks.split_stems(mix, speech_hint, media_hint), "soft_mask", self._license)


neural_separator = NeuralSourceSeparator()
