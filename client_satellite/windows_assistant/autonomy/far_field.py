from __future__ import annotations

import logging
import os
from pathlib import Path

import numpy as np

log = logging.getLogger("nuxiva.localear.far_field")

TARGET_RMS = 0.075
MAX_GAIN = 14.0
PEAK = 0.96
HIGHPASS_HZ = 90.0
RATE = 16000.0


def highpass(samples: np.ndarray) -> np.ndarray:
    if samples.size == 0:
        return samples
    rc = 1.0 / (2.0 * np.pi * HIGHPASS_HZ)
    alpha = rc / (rc + 1.0 / RATE)
    diff = np.diff(samples, prepend=samples[:1])
    out = np.empty_like(samples, dtype=np.float32)
    acc = 0.0
    for idx, d in enumerate(diff):
        acc = alpha * (acc + float(d))
        out[idx] = acc
    return out


def condition_far_field(audio: bytes | np.ndarray) -> bytes | np.ndarray:
    if isinstance(audio, (bytes, bytearray, memoryview)):
        if len(audio) < 2 or len(audio) % 2 != 0:
            return bytes(audio)
        raw = np.frombuffer(audio, dtype="<i2").astype(np.float32) / 32768.0
        cleaned = _enhance_float(raw)
        pcm = (np.clip(cleaned, -1.0, 32767.0 / 32768.0) * 32768.0).astype("<i2")
        return pcm.tobytes()
    if isinstance(audio, np.ndarray):
        return _enhance_float(audio.astype(np.float32))
    return audio


def _enhance_float(samples: np.ndarray) -> np.ndarray:
    if samples.size == 0:
        return samples
    hp = highpass(np.nan_to_num(samples, nan=0.0, posinf=0.0, neginf=0.0))
    rms = float(np.sqrt(np.mean(hp * hp)))
    if rms < 1e-5:
        return hp
    gain = min(MAX_GAIN, max(1.0, TARGET_RMS / max(rms, 1e-6)))
    boosted = hp * gain
    return (PEAK * np.tanh(boosted / PEAK)).astype(np.float32)


def isolator_model_configured() -> bool:
    raw = os.environ.get("NUXIVA_EAR_ISOLATOR_MODEL", "").strip()
    if not raw or "\x00" in raw or ".." in Path(raw).parts:
        return False
    p = Path(raw)
    return p.suffix.lower() == ".onnx" and p.is_file()
