from __future__ import annotations

import asyncio
import logging
import re
import time
from dataclasses import dataclass, field
from typing import Any, Awaitable, Callable

import numpy as np

import earconf
from learner import learner

log = logging.getLogger("nuxiva.ear.stream")

RATE = 16000
MAX_TURN_S = 90.0
COMPLETE_HOLD_S = 0.55
PUNCTUATED_HOLD_S = 0.38
INCOMPLETE_HOLD_S = 1.95
WAKE_ONLY_HOLD_S = 2.40

TRAILING_INCOMPLETE = frozenset({
    # Italian conjunctions, prepositions, fillers, relative pronouns
    "e", "ed", "o", "od", "oppure", "ma", "però", "pero", "perché", "perche",
    "quindi", "allora", "cioè", "cioe", "tipo", "che", "di", "a", "ad", "da",
    "in", "con", "su", "per", "tra", "fra", "se", "mentre", "quando", "dove",
    "come", "anche", "inoltre", "poi", "dopo", "prima", "verso", "senza",
    "ehm", "uhm", "mmm", "beh", "dunque", "praticamente", "comunque",
    # English
    "and", "or", "but", "because", "so", "that", "which", "with", "for", "to",
    "from", "about", "if", "when", "while", "then", "also", "um", "uh", "like",
    # Spanish / French
    "y", "pero", "porque", "entonces", "que", "con", "para", "si",
    "et", "mais", "parce", "donc", "alors", "avec", "pour",
})

WORD_RE = re.compile(r"[a-zàèéìòùüñç']+", re.I)


def enabled() -> bool:
    """Continuous Gemini-Live-style listening stream (100% local, zero LLM tokens, ON by default)."""
    if not earconf.flag("NUXIVA_EAR_CONTINUOUS_STREAM", True):
        return False
    try:
        try:
            from agenti.ear.algorithms import active_stt_algorithm
        except ImportError:
            from algorithms import active_stt_algorithm
        return active_stt_algorithm() != "faster_whisper_batch"
    except Exception:
        return True


def looks_incomplete(text: str) -> bool:
    stripped = (text or "").strip()
    if not stripped:
        return True
    if stripped.endswith((",", ";", ":", "...", "…", "-")):
        return True
    words = WORD_RE.findall(stripped)
    if not words:
        return True
    if words[-1].lower() in TRAILING_INCOMPLETE:
        return True
    return False


def looks_complete(text: str) -> bool:
    stripped = (text or "").strip()
    if not stripped or looks_incomplete(stripped):
        return False
    return stripped.endswith(("?", "!", "."))


def recommended_hold(text: str, *, wake_only: bool = False) -> float:
    if wake_only:
        return earconf.number("NUXIVA_EAR_WAKE_CONTINUE_S", WAKE_ONLY_HOLD_S, 0.8, 5.0)
    if looks_incomplete(text):
        return earconf.number("NUXIVA_EAR_INCOMPLETE_HOLD_S", INCOMPLETE_HOLD_S, 0.8, 4.0)
    if looks_complete(text):
        return earconf.number("NUXIVA_EAR_COMPLETE_HOLD_S", PUNCTUATED_HOLD_S, 0.2, 1.5)
    return earconf.number("NUXIVA_EAR_STREAM_HOLD_S", COMPLETE_HOLD_S, 0.25, 2.0)


@dataclass
class PendingTurn:
    texts: list[str] = field(default_factory=list)
    audios: list[np.ndarray] = field(default_factory=list)
    probes: list[np.ndarray] = field(default_factory=list)
    lang: str = "it"
    ms: int = 0
    woke: bool = False
    followup: bool = False
    caption: dict[str, Any] = field(default_factory=dict)
    stages: dict[str, Any] = field(default_factory=dict)
    started_at: float = 0.0
    updated_at: float = 0.0

    def full_text(self) -> str:
        return " ".join(part.strip() for part in self.texts if part.strip()).strip()

    def duration_s(self) -> float:
        return sum(len(a) for a in self.audios) / RATE

    def combined_audio(self) -> np.ndarray:
        return np.concatenate(self.audios) if len(self.audios) > 1 else self.audios[0]

    def combined_probe(self) -> np.ndarray | None:
        valid = [p for p in self.probes if p is not None and len(p) > 0]
        if not valid:
            return None
        return np.concatenate(valid) if len(valid) > 1 else valid[0]


class ContinuousStream:
    """Stitches consecutive speech segments into a seamless continuous turn with adaptive hold."""

    def __init__(
        self,
        is_speaking_now: Callable[[], bool],
        deliver_fn: Callable[..., Awaitable[None]],
        clock: Callable[[], float] = time.monotonic,
    ) -> None:
        self._is_speaking_now = is_speaking_now
        self._deliver_fn = deliver_fn
        self._clock = clock
        self._turn: PendingTurn | None = None
        self._timer: asyncio.Task | None = None
        self._hold_s: float = COMPLETE_HOLD_S
        self._max_turn_s: float = earconf.number("NUXIVA_EAR_MAX_TURN_S", MAX_TURN_S, 15.0, 300.0)

    @property
    def has_pending(self) -> bool:
        return self._turn is not None

    def cancel(self) -> None:
        if self._timer is not None and not self._timer.done():
            self._timer.cancel()
        self._timer = None
        self._turn = None

    def on_speech_activity(self) -> None:
        """Called when new voiced frames arrive: postpone pending flush so fast/continuous speech stitches."""
        if self._turn is not None and self._timer is not None and not self._timer.done():
            self._timer.cancel()
            self._timer = None

    def on_silence_tick(self) -> None:
        """Called when speech is inactive: ensure timer is armed if a turn is buffered."""
        if self._turn is not None and (self._timer is None or self._timer.done()):
            self._arm(self._hold_s)

    def _is_wake_only_text(self, text: str) -> bool:
        found = learner.find_wake(text)
        if not found or found[0] >= 3:
            return False
        rest = text[found[1]:].strip(" ,.!?")
        return len(rest) <= 2

    async def push(
        self,
        text: str,
        lang: str,
        ms: int,
        clean: np.ndarray,
        woke: bool,
        followup: bool,
        caption: dict[str, Any],
        stages: dict[str, Any],
        probe_audio: np.ndarray | None = None,
        forced_split: bool = False,
    ) -> None:
        now = self._clock()
        if self._timer is not None and not self._timer.done():
            self._timer.cancel()
            self._timer = None

        if self._turn is None:
            self._turn = PendingTurn(
                texts=[text],
                audios=[clean],
                probes=[probe_audio] if probe_audio is not None else [],
                lang=lang,
                ms=ms,
                woke=woke,
                followup=followup,
                caption=caption,
                stages=dict(stages or {}),
                started_at=now,
                updated_at=now,
            )
        else:
            self._turn.texts.append(text)
            self._turn.audios.append(clean)
            if probe_audio is not None:
                self._turn.probes.append(probe_audio)
            self._turn.lang = lang or self._turn.lang
            self._turn.ms += ms
            self._turn.woke = self._turn.woke or woke
            self._turn.followup = self._turn.followup or followup
            if caption and caption.get("utt"):
                self._turn.caption = caption
            self._turn.updated_at = now

        full = self._turn.full_text()
        wake_only = self._turn.woke and self._is_wake_only_text(full)
        self._hold_s = recommended_hold(full, wake_only=wake_only)

        # If max turn length reached, flush immediately so memory stays bounded.
        if self._turn.duration_s() >= self._max_turn_s:
            await self.flush_now()
            return

        # If this segment was split mid-speech (too_long) or the user is already speaking again,
        # keep accumulating without firing yet.
        if forced_split or self._is_speaking_now():
            return

        self._arm(self._hold_s)

    def _arm(self, delay_s: float) -> None:
        if self._timer is not None and not self._timer.done():
            self._timer.cancel()
        self._timer = asyncio.create_task(self._delayed_flush(delay_s))

    async def _delayed_flush(self, delay_s: float) -> None:
        try:
            await asyncio.sleep(delay_s)
            if self._is_speaking_now():
                return
            await self.flush_now()
        except asyncio.CancelledError:
            return

    async def flush_now(self) -> None:
        turn = self._turn
        self._turn = None
        if self._timer is not None and not self._timer.done() and self._timer is not asyncio.current_task():
            self._timer.cancel()
        self._timer = None
        if turn is None:
            return
        full = turn.full_text()
        audio = turn.combined_audio()
        probe = turn.combined_probe()
        await self._deliver_fn(full, turn.lang, turn.ms, audio, turn.woke, turn.followup, turn.caption, turn.stages, probe)
