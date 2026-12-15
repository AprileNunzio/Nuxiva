from __future__ import annotations

import threading
import time
from dataclasses import dataclass
from typing import Any

DEFAULT_TTL_S = 5.0
TV_ANGLE_TOLERANCE_DEG = 22.0


@dataclass(frozen=True, slots=True)
class VisualContext:
    tv_on: bool
    tv_azimuth_deg: float | None
    room: str
    speaker_visible: bool
    lips_moving: bool
    liveness_ok: bool
    people_count: int
    updated_at: float


@dataclass(frozen=True, slots=True)
class FusionVerdict:
    active: bool
    tv_on: bool
    media_boost: float
    lip_sync: str
    room: str


class VisualContextStore:
    def __init__(self, ttl_s: float = DEFAULT_TTL_S) -> None:
        self._ttl_s = max(0.5, float(ttl_s))
        self._lock = threading.Lock()
        self._ctx: VisualContext | None = None

    def update(self, payload: dict[str, Any], now: float | None = None) -> VisualContext:
        ts = now if now is not None else time.time()
        raw_az = payload.get("tv_azimuth_deg")
        tv_az = float(raw_az) if isinstance(raw_az, (int, float)) and not isinstance(raw_az, bool) and -90.0 <= float(raw_az) <= 90.0 else None
        room = str(payload.get("room") or "").strip()[:40]
        count = payload.get("people_count")
        people_count = max(0, min(64, int(count))) if isinstance(count, int) and not isinstance(count, bool) else 0
        ctx = VisualContext(
            tv_on=bool(payload.get("tv_on")),
            tv_azimuth_deg=tv_az,
            room=room,
            speaker_visible=bool(payload.get("speaker_visible")),
            lips_moving=bool(payload.get("lips_moving")),
            liveness_ok=bool(payload.get("liveness_ok", True)),
            people_count=people_count,
            updated_at=ts,
        )
        with self._lock:
            self._ctx = ctx
        return ctx

    def current(self, now: float | None = None) -> VisualContext | None:
        ts = now if now is not None else time.time()
        with self._lock:
            if self._ctx is None or ts - self._ctx.updated_at > self._ttl_s:
                return None
            return self._ctx

    def clear(self) -> None:
        with self._lock:
            self._ctx = None


def fuse(
    speech_share: float,
    media_score: float,
    direction_class: str,
    azimuth_deg: float | None,
    visual: VisualContext | None,
) -> FusionVerdict:
    if visual is None:
        return FusionVerdict(False, False, 0.0, "unavailable", "")
    media_boost = 0.0
    if visual.tv_on:
        aligned = (
            azimuth_deg is not None
            and visual.tv_azimuth_deg is not None
            and abs(azimuth_deg - visual.tv_azimuth_deg) <= TV_ANGLE_TOLERANCE_DEG
        )
        media_boost = 0.35 if (direction_class == "static_source" or aligned) else 0.2
    if speech_share >= 0.35 and visual.speaker_visible and visual.lips_moving and visual.liveness_ok:
        lip_sync = "confirmed"
    elif speech_share >= 0.45 and visual.speaker_visible and not visual.lips_moving and media_score < 0.5:
        lip_sync = "spoof_suspect"
    else:
        lip_sync = "neutral"
    return FusionVerdict(True, visual.tv_on, round(media_boost, 3), lip_sync, visual.room)


visual_store = VisualContextStore()
