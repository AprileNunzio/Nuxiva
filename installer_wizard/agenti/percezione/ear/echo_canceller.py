from __future__ import annotations

from dataclasses import dataclass

import numpy as np

BLOCK = 160
PARTITIONS = 12
STEP = 0.5
SMOOTH = 0.9
EPS = 1e-8
REF_FLOOR = 1e-7
ERLE_CLAMP_DB = 60.0
DIVERGE = 1.5
MIN_TRUST = 0.15


@dataclass(frozen=True, slots=True)
class EchoResult:
    residual: np.ndarray
    echo_estimate: np.ndarray
    erle_db: float
    reference_active: bool


class PartitionedEchoCanceller:
    def __init__(self, block: int = BLOCK, partitions: int = PARTITIONS, step: float = STEP) -> None:
        if block < 16 or partitions < 1 or not 0.0 < step <= 1.0:
            raise ValueError("ear.echo.config")
        self.block = block
        self.partitions = partitions
        self.step = step
        self.reset()

    def reset(self) -> None:
        bins = self.block + 1
        self._weights = np.zeros((self.partitions, bins), dtype=np.complex128)
        self._history = np.zeros((self.partitions, bins), dtype=np.complex128)
        self._prev_ref = np.zeros(self.block, dtype=np.float64)
        self._power = np.full(bins, 1e-3, dtype=np.float64)
        self._mic_tail = np.zeros(0, dtype=np.float64)
        self._ref_tail = np.zeros(0, dtype=np.float64)

    def process(self, mic: np.ndarray, reference: np.ndarray) -> EchoResult:
        d = np.nan_to_num(np.asarray(mic, dtype=np.float64).reshape(-1))
        x = np.nan_to_num(np.asarray(reference, dtype=np.float64).reshape(-1))
        size = min(d.size, x.size)
        d = np.concatenate([self._mic_tail, d[:size]])
        x = np.concatenate([self._ref_tail, x[:size]])
        blocks = d.size // self.block
        used = blocks * self.block
        self._mic_tail, self._ref_tail = d[used:], x[used:]
        residual = np.zeros(used, dtype=np.float64)
        echo = np.zeros(used, dtype=np.float64)
        active = False
        for i in range(blocks):
            lo = i * self.block
            e, y, live = self._step(d[lo:lo + self.block], x[lo:lo + self.block])
            residual[lo:lo + self.block], echo[lo:lo + self.block] = e, y
            active = active or live
        return EchoResult(residual.astype(np.float32), echo.astype(np.float32), _erle(d[:used], residual), active)

    def _step(self, d: np.ndarray, x: np.ndarray) -> tuple[np.ndarray, np.ndarray, bool]:
        spectrum = np.fft.rfft(np.concatenate([self._prev_ref, x]))
        self._prev_ref = x.copy()
        self._history = np.roll(self._history, 1, axis=0)
        self._history[0] = spectrum
        estimate = np.fft.irfft(np.sum(self._weights * self._history, axis=0))[self.block:]
        error = d - estimate
        live = float(np.mean(x * x)) > REF_FLOOR
        if not live:
            return error, estimate, False
        error_power = float(np.mean(error * error))
        echo_power = float(np.mean(estimate * estimate))
        if error_power > DIVERGE * float(np.mean(d * d)) + EPS:
            self._weights *= 0.5
            return d.copy(), np.zeros_like(d), True
        trust = max(MIN_TRUST, echo_power / (echo_power + error_power + EPS))
        power = np.sum(np.abs(self._history) ** 2, axis=0)
        self._power = SMOOTH * self._power + (1.0 - SMOOTH) * power
        err_spec = np.fft.rfft(np.concatenate([np.zeros(self.block), error]))
        gradient = np.conj(self._history) * err_spec[None, :] / (self._power[None, :] + EPS)
        limited = np.fft.rfft(np.fft.irfft(gradient, axis=1)[:, :self.block], n=2 * self.block, axis=1)
        self._weights += self.step * trust * limited
        return error, estimate, True


def _erle(mic: np.ndarray, residual: np.ndarray) -> float:
    before = float(np.sum(mic * mic)) + EPS
    after = float(np.sum(residual * residual)) + EPS
    return float(np.clip(10.0 * np.log10(before / after), 0.0, ERLE_CLAMP_DB))
