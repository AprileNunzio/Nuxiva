from __future__ import annotations

import asyncio
import base64
import binascii
import logging
import threading
import time
import weakref
from typing import Any

import numpy as np

import audio_bus
import av_fusion
import earconf
from link_state import LINK, save_link

log = logging.getLogger("nuxiva.ear.live_sound")

SAMPLE_RATE = 16000
WINDOW = 8000
BUFFER_LIMIT = WINDOW * 4
REFERENCE_SECONDS = 4
REFERENCE_MAX_AGE_S = 1.0
REFERENCE_MAX_B64 = 96000
ANNOUNCE_COOLDOWN_S = 30.0
SAVE_EVERY_S = 2.0
IDENTICAL_EPS = 1e-4


class PlaybackReference:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._samples = np.zeros(0, dtype=np.float32)
        self._last_push = 0.0

    def push(self, pcm: bytes, now: float | None = None) -> int:
        usable = len(pcm) - len(pcm) % 2
        if usable <= 0:
            return 0
        chunk = np.frombuffer(pcm[:usable], dtype="<i2").astype(np.float32) / 32768.0
        with self._lock:
            self._samples = np.concatenate([self._samples, chunk])[-REFERENCE_SECONDS * SAMPLE_RATE:]
            self._last_push = now if now is not None else time.monotonic()
        return int(chunk.size)

    def push_message(self, msg: dict) -> int:
        payload = msg.get("pcm")
        if not isinstance(payload, str) or not payload or len(payload) > REFERENCE_MAX_B64:
            return 0
        try:
            return self.push(base64.b64decode(payload, validate=True))
        except (binascii.Error, ValueError):
            return 0

    def window(self, size: int, now: float | None = None) -> np.ndarray | None:
        current = now if now is not None else time.monotonic()
        with self._lock:
            if self._samples.size == 0 or current - self._last_push > REFERENCE_MAX_AGE_S:
                return None
            out = self._samples[-size:]
            if out.size < size:
                out = np.concatenate([np.zeros(size - out.size, dtype=np.float32), out])
            return out.copy()


reference = PlaybackReference()


def enabled() -> bool:
    return earconf.flag("NUXIVA_EAR_AMBIENT_BUS", True)


def _channels(session: Any) -> list[np.ndarray] | None:
    source = getattr(session, "channels", None)
    if source is None:
        return None
    rows = [np.frombuffer(data, dtype="<i2").astype(np.float32) / 32768.0
            for _, _, data in source.recent(WINDOW) if data]
    return rows[:2] if len(rows) >= 2 and len({r.size for r in rows[:2]}) == 1 else None


def _active_source_name(session: Any) -> str:
    source = getattr(session, "channels", None)
    if source is None:
        return ""
    rows = source.recent(1)
    if not rows:
        return ""
    best = max(rows, key=lambda item: float(item[1]))
    return str(best[0] or "")


class LiveSoundTap:
    def __init__(self, bus: audio_bus.MultiStemAudioBus | None = None) -> None:
        self.bus = bus or audio_bus.MultiStemAudioBus()
        self._raw = np.zeros(0, dtype=np.float32)
        self._enhanced = np.zeros(0, dtype=np.float32)
        self._busy = False
        self._tasks: set[asyncio.Task] = set()
        self._announced: dict[str, float] = {}
        self._last_save = 0.0
        self.stats: dict[str, Any] = {"windows": 0, "events": 0, "suppressed": 0, "errors": 0, "overruns": 0, "latency_ms": 0.0}
        self.last: dict[str, Any] = {}

    def push(self, session: Any, raw: np.ndarray, enhanced: np.ndarray, media: bool, now: float) -> None:
        self._raw = np.concatenate([self._raw, raw])[-BUFFER_LIMIT:]
        self._enhanced = np.concatenate([self._enhanced, enhanced])[-BUFFER_LIMIT:]
        if self._busy:
            self.stats["overruns"] += int(self._raw.size >= WINDOW)
            return
        if self._raw.size < WINDOW:
            return
        window, self._raw = self._raw[:WINDOW], self._raw[WINDOW:]
        speech, self._enhanced = self._enhanced[:WINDOW], self._enhanced[WINDOW:]
        self._busy = True
        task = asyncio.get_running_loop().create_task(self._run(session, window, speech, media, now))
        self._tasks.add(task)
        task.add_done_callback(self._tasks.discard)

    async def _run(self, session: Any, raw: np.ndarray, speech: np.ndarray, media: bool, now: float) -> None:
        started = time.perf_counter()
        stem = None if speech.size != raw.size or float(np.max(np.abs(raw - speech))) < IDENTICAL_EPS else speech
        try:
            result = await asyncio.to_thread(
                self.bus.process_frame, raw, stem, media, False, "idle", now,
                reference=reference.window(raw.size), channels=_channels(session),
                visual=av_fusion.visual_store.current(now), source_name=_active_source_name(session))
        except (ValueError, RuntimeError, OSError) as exc:
            self.stats["errors"] += 1
            log.warning("Elaborazione del bus audio non riuscita: %s", exc)
            return
        finally:
            self._busy = False
        self.stats["latency_ms"] = round((time.perf_counter() - started) * 1000.0, 1)
        self.stats["windows"] += 1
        self.stats["suppressed"] += len(result["suppressed_by_media"])
        await self._publish(session, result, now)

    async def _publish(self, session: Any, result: dict[str, Any], now: float) -> None:
        keys = ("stems", "media_score", "echo", "direction", "scene", "baseline", "av_fusion", "separator_mode", "backbone_mode")
        self.last = {k: result[k] for k in keys if k in result}
        for row in result["ambient_events"]:
            name = str(row["event"])
            if row["debounced_truth"] != "true" or now - self._announced.get(name, 0.0) < ANNOUNCE_COOLDOWN_S:
                continue
            self._announced[name] = now
            self.stats["events"] += 1
            payload = {"event": name, "confidence": row["confidence"], "p0": bool(row.get("p0")),
                       "direction": result["direction"]["class"], "zone": result["direction"].get("zone", "unknown"),
                       "scene": result["scene"]["label"]}
            self.last["last_event"] = {**payload, "at": now}
            await session.broadcast(type="ambient_event", **payload)
        self.persist(now)

    def status(self) -> dict[str, Any]:
        return {"enabled": enabled(), **self.stats, **self.last, "static_lags": self.bus.static_lags(),
                "reference_active": reference.window(1) is not None}

    def persist(self, now: float) -> None:
        if now - self._last_save >= SAVE_EVERY_S:
            self._last_save = now
            LINK["ambient"] = self.status()
            save_link()


_TAPS: "weakref.WeakKeyDictionary[Any, LiveSoundTap]" = weakref.WeakKeyDictionary()


def observe(session: Any, raw: np.ndarray, enhanced: np.ndarray, media: bool, now: float) -> None:
    if not enabled():
        return
    tap = _TAPS.get(session)
    if tap is None:
        tap = _TAPS[session] = LiveSoundTap()
    tap.push(session, raw, enhanced, media, now)


async def frame_events(session: Any, raw: np.ndarray, enhanced: np.ndarray, media: bool, now: float) -> None:
    for event in session.danger.frame(enhanced, media, session.nuxiva_speaking):
        await session.broadcast(type="danger", source="sound", **event)
    observe(session, raw, enhanced, media, now)
