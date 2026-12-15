from __future__ import annotations

import json
import math
import os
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
ZONES_ENV = "NUXIVA_EAR_ZONES"
DEFAULT_ZONES = (
    ("left_zone", -90.0, -25.0),
    ("center_zone", -25.0, 25.0),
    ("right_zone", 25.0, 90.0),
)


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


def _fractional_shift(signal: np.ndarray, delay_samples: float) -> np.ndarray:
    x = np.nan_to_num(np.asarray(signal, dtype=np.float64).reshape(-1))
    if x.size == 0 or abs(delay_samples) < 1e-6:
        return x.astype(np.float32)
    n = 1 << (x.size - 1).bit_length()
    freqs = np.fft.rfftfreq(n)
    phase = np.exp(-2j * np.pi * freqs * delay_samples)
    shifted = np.fft.irfft(np.fft.rfft(x, n) * phase, n)[:x.size]
    return shifted.astype(np.float32)


class DelayAndSumBeamformer:
    def steer(self, channels: list[np.ndarray], lag_samples: float) -> np.ndarray:
        if not channels:
            return np.zeros(0, dtype=np.float32)
        size = min(np.asarray(c).size for c in channels)
        if size == 0:
            return np.zeros(0, dtype=np.float32)
        acc = np.zeros(size, dtype=np.float64)
        for idx, ch in enumerate(channels):
            arr = np.nan_to_num(np.asarray(ch, dtype=np.float32).reshape(-1)[:size])
            acc += _fractional_shift(arr, float(idx) * float(lag_samples))
        return np.clip(acc / float(len(channels)), -1.0, 1.0).astype(np.float32)

    def null_static(self, channels: list[np.ndarray], static_lag: float) -> np.ndarray:
        if len(channels) < 2:
            return np.asarray(channels[0], dtype=np.float32).reshape(-1) if channels else np.zeros(0, dtype=np.float32)
        size = min(np.asarray(channels[0]).size, np.asarray(channels[1]).size)
        if size == 0:
            return np.zeros(0, dtype=np.float32)
        a = np.nan_to_num(np.asarray(channels[0], dtype=np.float32).reshape(-1)[:size])
        b = _fractional_shift(np.asarray(channels[1], dtype=np.float32).reshape(-1)[:size], float(static_lag))
        return np.clip((a - b) * 0.5, -1.0, 1.0).astype(np.float32)


class ZoneMapper:
    def __init__(self, zones: list[tuple[str, float, float]] | None = None) -> None:
        self._zones = zones if zones is not None else self._load_env()

    @staticmethod
    def _load_env() -> list[tuple[str, float, float]]:
        raw = os.environ.get(ZONES_ENV, "").strip()
        if not raw:
            return list(DEFAULT_ZONES)
        try:
            items = json.loads(raw)
        except ValueError:
            return list(DEFAULT_ZONES)
        parsed: list[tuple[str, float, float]] = []
        if isinstance(items, list):
            for item in items[:16]:
                if not isinstance(item, dict):
                    continue
                name = str(item.get("name", "")).strip()[:40]
                lo, hi = item.get("min_deg"), item.get("max_deg")
                if name and isinstance(lo, (int, float)) and isinstance(hi, (int, float)) and hi >= lo:
                    parsed.append((name, float(lo), float(hi)))
        return parsed or list(DEFAULT_ZONES)

    def locate(self, azimuth_deg: float | None, source_name: str = "") -> str:
        lower = source_name.lower()
        for name, _, _ in self._zones:
            if name.lower() in lower and lower:
                return name
        if azimuth_deg is None:
            return "unknown"
        for name, lo, hi in self._zones:
            if lo <= azimuth_deg <= hi:
                return name
        return "unknown"
