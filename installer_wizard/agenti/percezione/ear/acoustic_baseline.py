from __future__ import annotations

import datetime
import json
import math
import os
import threading
import time
from dataclasses import dataclass
from pathlib import Path
from typing import Any

import numpy as np

MIN_SAMPLES = 20
ANOMALY_Z = 3.2
STD_FLOORS = (2.5, 0.04, 0.35, 0.15)
SAVE_EVERY_S = 60.0
MAX_BUCKETS = 96
DEFAULT_PATH = "/var/lib/nuxiva/ear_acoustic_baseline.json"
PATH_ENV = "NUXIVA_EAR_BASELINE_PATH"


def time_slot(now: float) -> str:
    hour = datetime.datetime.fromtimestamp(now).hour
    if hour < 6:
        return "night"
    if hour < 12:
        return "morning"
    if hour < 18:
        return "afternoon"
    return "evening"


@dataclass(frozen=True, slots=True)
class BaselineReading:
    bucket: str
    samples: int
    ready: bool
    zscore: float
    anomalous: bool


class _Bucket:
    __slots__ = ("count", "mean", "m2", "last_seen")

    def __init__(self, count: int = 0, mean: list[float] | None = None,
                 m2: list[float] | None = None, last_seen: float = 0.0) -> None:
        self.count = count
        self.mean = list(mean) if mean is not None else [0.0, 0.0, 0.0, 0.0]
        self.m2 = list(m2) if m2 is not None else [0.0, 0.0, 0.0, 0.0]
        self.last_seen = last_seen

    def zscore(self, features: tuple[float, float, float, float]) -> float:
        if self.count < MIN_SAMPLES:
            return 0.0
        sq = 0.0
        for i, val in enumerate(features):
            var = self.m2[i] / max(1, self.count - 1)
            std = max(STD_FLOORS[i], math.sqrt(max(0.0, var)))
            d = (val - self.mean[i]) / std
            sq += d * d
        return math.sqrt(sq / float(len(features)))

    def update(self, features: tuple[float, float, float, float], now: float) -> None:
        self.count += 1
        self.last_seen = now
        for i, val in enumerate(features):
            delta = val - self.mean[i]
            self.mean[i] += delta / float(self.count)
            delta2 = val - self.mean[i]
            self.m2[i] += delta * delta2

    def to_dict(self) -> dict[str, Any]:
        return {
            "count": self.count,
            "mean": [round(v, 5) for v in self.mean],
            "m2": [round(v, 5) for v in self.m2],
            "last_seen": round(self.last_seen, 2),
        }


class AdaptiveAcousticBaseline:
    def __init__(self, store_path: Path | None = None) -> None:
        raw_path = os.environ.get(PATH_ENV, DEFAULT_PATH).strip()
        self._path = store_path if store_path is not None else (Path(raw_path) if raw_path else None)
        self._lock = threading.Lock()
        self._buckets: dict[str, _Bucket] = {}
        self._last_save = 0.0
        self._load()

    def _load(self) -> None:
        if self._path is None or not self._path.is_file():
            return
        try:
            data = json.loads(self._path.read_text(encoding="utf-8"))
        except (OSError, ValueError):
            return
        if not isinstance(data, dict):
            return
        for key, item in list(data.items())[:MAX_BUCKETS]:
            if not isinstance(item, dict):
                continue
            mean = item.get("mean")
            m2 = item.get("m2")
            count = item.get("count")
            if isinstance(count, int) and isinstance(mean, list) and isinstance(m2, list) and len(mean) == 4 and len(m2) == 4:
                self._buckets[str(key)[:64]] = _Bucket(
                    count=max(0, count),
                    mean=[float(v) for v in mean],
                    m2=[max(0.0, float(v)) for v in m2],
                    last_seen=float(item.get("last_seen") or 0.0),
                )

    def _save_unlocked(self, now: float) -> None:
        if self._path is None or now - self._last_save < SAVE_EVERY_S:
            return
        if not self._path.parent.exists():
            return
        self._last_save = now
        tmp = self._path.with_suffix(".tmp")
        try:
            payload = {k: b.to_dict() for k, b in self._buckets.items()}
            tmp.write_text(json.dumps(payload, separators=(",", ":")), encoding="utf-8")
            os.replace(tmp, self._path)
        except OSError:
            pass

    def observe(
        self,
        energy: float,
        flatness: float,
        centroid_hz: float,
        modulation: float,
        room: str = "default",
        now: float | None = None,
    ) -> BaselineReading:
        ts = now if now is not None else time.time()
        clean_room = (room or "default").strip().lower()[:32] or "default"
        key = f"{clean_room}:{time_slot(ts)}"
        rms_db = 20.0 * math.log10(max(1e-6, float(energy)))
        features = (
            rms_db,
            float(np.clip(flatness, 0.0, 1.0)),
            float(np.clip(centroid_hz / 1000.0, 0.0, 8.0)),
            float(np.clip(modulation, 0.0, 10.0)),
        )
        with self._lock:
            bucket = self._buckets.get(key)
            if bucket is None:
                if len(self._buckets) >= MAX_BUCKETS:
                    oldest = min(self._buckets, key=lambda k: self._buckets[k].last_seen)
                    del self._buckets[oldest]
                bucket = self._buckets[key] = _Bucket()
            ready = bucket.count >= MIN_SAMPLES
            z = bucket.zscore(features)
            anomalous = ready and z >= ANOMALY_Z
            if not anomalous:
                bucket.update(features, ts)
            self._save_unlocked(ts)
            return BaselineReading(key, bucket.count, ready, round(z, 3), anomalous)

    def snapshot(self) -> dict[str, Any]:
        with self._lock:
            return {
                "buckets": len(self._buckets),
                "ready_buckets": sum(1 for b in self._buckets.values() if b.count >= MIN_SAMPLES),
            }
