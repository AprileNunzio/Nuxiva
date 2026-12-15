from __future__ import annotations

from dataclasses import dataclass

import numpy as np

N_FFT = 512
HOP = 256
EPS = 1e-10
MASK_FLOOR = 1e-4

_WINDOW = np.sqrt(0.5 - 0.5 * np.cos(2.0 * np.pi * np.arange(N_FFT) / N_FFT)).astype(np.float32)


@dataclass(frozen=True, slots=True)
class StemSet:
    speech: np.ndarray
    media: np.ndarray
    ambient: np.ndarray
    raw: np.ndarray
    speech_share: float
    media_share: float
    ambient_share: float


def stft(signal: np.ndarray) -> np.ndarray:
    x = np.pad(np.asarray(signal, dtype=np.float32).reshape(-1), (N_FFT, N_FFT + HOP))
    count = (x.size - N_FFT) // HOP + 1
    index = np.arange(N_FFT)[None, :] + HOP * np.arange(count)[:, None]
    return np.fft.rfft(x[index] * _WINDOW[None, :], axis=1)


def istft(spec: np.ndarray, length: int) -> np.ndarray:
    frames = np.fft.irfft(spec, n=N_FFT, axis=1).astype(np.float32) * _WINDOW[None, :]
    total = HOP * (frames.shape[0] - 1) + N_FFT
    out = np.zeros(total, dtype=np.float32)
    for i in range(frames.shape[0]):
        out[i * HOP:i * HOP + N_FFT] += frames[i]
    return out[N_FFT:N_FFT + length]


def _power(spec: np.ndarray) -> np.ndarray:
    return spec.real * spec.real + spec.imag * spec.imag


def split_stems(raw: np.ndarray, speech: np.ndarray | None, media_estimate: np.ndarray | None) -> StemSet:
    mix = np.asarray(raw, dtype=np.float32).reshape(-1)
    if mix.size == 0:
        empty = np.zeros(0, dtype=np.float32)
        return StemSet(empty, empty, empty, empty, 0.0, 0.0, 0.0)
    raw_spec = stft(mix)
    raw_power = _power(raw_spec)
    speech_power = _aligned_power(speech, mix.size, raw_power.shape)
    media_power = _aligned_power(media_estimate, mix.size, raw_power.shape)
    speech_power = np.minimum(speech_power, raw_power)
    media_power = np.minimum(media_power, np.maximum(raw_power - speech_power, 0.0))
    ambient_power = np.maximum(raw_power - speech_power - media_power, 0.0) + MASK_FLOOR * raw_power
    total = speech_power + media_power + ambient_power + EPS
    masks = (speech_power / total, media_power / total, ambient_power / total)
    stems = [istft(raw_spec * m, mix.size) for m in masks]
    weights = raw_power / (float(np.sum(raw_power)) + EPS)
    shares = [float(np.sum(m * weights)) for m in masks]
    return StemSet(stems[0], stems[1], stems[2], mix, shares[0], shares[1], shares[2])


def _aligned_power(signal: np.ndarray | None, length: int, shape: tuple[int, ...]) -> np.ndarray:
    if signal is None:
        return np.zeros(shape, dtype=np.float32)
    arr = np.asarray(signal, dtype=np.float32).reshape(-1)
    if arr.size != length:
        fixed = np.zeros(length, dtype=np.float32)
        fixed[:min(length, arr.size)] = arr[:length]
        arr = fixed
    return _power(stft(arr))
