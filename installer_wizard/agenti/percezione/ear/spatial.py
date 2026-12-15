from __future__ import annotations

import math
from dataclasses import dataclass

import numpy as np

SPEED_OF_SOUND = 343.0
SAMPLE_RATE = 16000
DEFAULT_SPACING_M = 0.08
MIN_PEAK_RATIO = 1.6
STATIC_AFTER_S = 20.0
BIN_TOLERANCE = 1
BIN_FORGET_S = 300.0
MAX_BINS = 32


@dataclass(frozen=True, slots=True)
class Bearing:
    lag_samples: int
    azimuth_deg: float | None
    peak_ratio: float
    reliable: bool


class GccPhatDoa:
    def __init__(self, spacing_m: float = DEFAULT_SPACING_M, sample_rate: int = SAMPLE_RATE) -> None:
        if not 0.005 <= spacing_m <= 2.0:
            raise ValueError("ear.doa.spacing")
        self.spacing_m = spacing_m
        self.sample_rate = sample_rate
        self.max_lag = max(1, math.ceil(spacing_m * sample_rate / SPEED_OF_SOUND))

    def estimate(self, first: np.ndarray, second: np.ndarray) -> Bearing:
        a = np.nan_to_num(np.asarray(first, dtype=np.float64).reshape(-1))
        b = np.nan_to_num(np.asarray(second, dtype=np.float64).reshape(-1))
        size = min(a.size, b.size)
        if size < 256:
            return Bearing(0, None, 0.0, False)
        n = 1 << (2 * size - 1).bit_length()
        cross = np.fft.rfft(a[:size], n) * np.conj(np.fft.rfft(b[:size], n))
        cross /= np.abs(cross) + 1e-12
        corr = np.fft.irfft(cross, n)
        window = np.concatenate([corr[-self.max_lag:], corr[:self.max_lag + 1]])
        peak = int(np.argmax(window))
        lag = peak - self.max_lag
        floor = float(np.mean(np.abs(window))) + 1e-12
        ratio = float(window[peak]) / floor
        return Bearing(lag, self._azimuth(lag), ratio, ratio >= MIN_PEAK_RATIO)

    def _azimuth(self, lag: int) -> float:
        value = lag * SPEED_OF_SOUND / (self.sample_rate * self.spacing_m)
        return round(math.degrees(math.asin(max(-1.0, min(1.0, value)))), 1)


@dataclass(slots=True)
class _Bin:
    lag: int
    first_seen: float
    last_seen: float
    active_s: float


class StaticSourceMap:
    def __init__(self, static_after_s: float = STATIC_AFTER_S) -> None:
        self.static_after_s = static_after_s
        self._bins: list[_Bin] = []

    def observe(self, bearing: Bearing, active: bool, now: float, dt: float) -> None:
        self._forget(now)
        if not active or not bearing.reliable:
            return
        found = self._find(bearing.lag_samples)
        if found is None:
            if len(self._bins) >= MAX_BINS:
                self._bins.sort(key=lambda item: item.last_seen)
                self._bins.pop(0)
            self._bins.append(_Bin(bearing.lag_samples, now, now, dt))
            return
        found.last_seen = now
        found.active_s += dt

    def classify(self, bearing: Bearing) -> str:
        if not bearing.reliable:
            return "unknown"
        found = self._find(bearing.lag_samples)
        if found is not None and found.active_s >= self.static_after_s:
            return "static_source"
        return "novel_direction"

    def static_lags(self) -> list[int]:
        return sorted(b.lag for b in self._bins if b.active_s >= self.static_after_s)

    def _find(self, lag: int) -> _Bin | None:
        for item in self._bins:
            if abs(item.lag - lag) <= BIN_TOLERANCE:
                return item
        return None

    def _forget(self, now: float) -> None:
        self._bins = [b for b in self._bins if now - b.last_seen < BIN_FORGET_S]
