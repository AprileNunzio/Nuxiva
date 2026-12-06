"""Who gets the local brain first.

Talking with the person always comes first. While a conversation is going on, and for a
short grace period after it, background work waits; a background request already running
on a local model is stopped at once and repeated, from the same point, when the brain is
free again. Background work has levels: assisting work resumes as soon as the person stops
talking, project work after a short quiet period, bulk work only after a longer one.
"""
import asyncio
import contextlib
import contextvars
import logging
import os
import time
from collections.abc import Awaitable, Callable

log = logging.getLogger("nuxiva.brain.priority")

INTERACTIVE, ASSIST, BACKGROUND, BULK = 0, 1, 2, 3
NAMES = {INTERACTIVE: "interactive", ASSIST: "assist", BACKGROUND: "background", BULK: "bulk"}
POLL_SECONDS = 0.5


def _seconds(name: str, default: float) -> float:
    try:
        return max(0.0, float(os.environ.get(name, default)))
    except ValueError:
        return default


QUIET = _seconds("NUXIVA_BACKGROUND_IDLE_SECONDS", 45.0)
GRACE = {INTERACTIVE: 0.0, ASSIST: 0.0, BACKGROUND: QUIET, BULK: QUIET * 4}
_level: contextvars.ContextVar[int] = contextvars.ContextVar("nuxiva_brain_priority", default=INTERACTIVE)


class Scheduler:
    def __init__(self) -> None:
        self.talking = 0
        self.last = float("-inf")
        self.running: set[asyncio.Future] = set()
        self.stopped: set[asyncio.Future] = set()
        self.preempted = 0
        self.paused = False
        self._bg_lock: asyncio.Lock | None = None
        self._bg_loop: asyncio.AbstractEventLoop | None = None

    def _lock(self) -> asyncio.Lock:
        loop = asyncio.get_running_loop()
        if self._bg_lock is None or self._bg_loop is not loop:
            self._bg_lock = asyncio.Lock()
            self._bg_loop = loop
        return self._bg_lock

    def level(self) -> int:
        return _level.get()

    def quiet_for(self) -> float:
        return 0.0 if self.talking else max(0.0, time.monotonic() - self.last)

    def free(self, level: int | None = None) -> bool:
        level = self.level() if level is None else level
        if level <= INTERACTIVE:
            return True
        return not self.talking and self.quiet_for() >= GRACE.get(level, GRACE[BULK])

    def view(self) -> dict:
        return {"talking": self.talking > 0, "quiet_seconds": round(min(self.quiet_for(), 86400.0), 1),
                "background_free": self.free(BACKGROUND), "waiting_background": len(self.running),
                "preempted": self.preempted, "grace_seconds": {NAMES[k]: v for k, v in GRACE.items()}}

    @contextlib.asynccontextmanager
    async def conversation(self):
        """Marks a turn of conversation: background requests on the brain stop until it is over."""
        self.talking += 1
        self.last = time.monotonic()
        self._note()
        for job in list(self.running):
            if not job.done():
                self.stopped.add(job)
                job.cancel()
        try:
            yield
        finally:
            self.talking = max(0, self.talking - 1)
            self.last = time.monotonic()

    @contextlib.contextmanager
    def background(self, level: int = BACKGROUND):
        token = _level.set(level)
        try:
            yield
        finally:
            _level.reset(token)

    async def wait_turn(self, level: int | None = None) -> None:
        level = self.level() if level is None else level
        while not self.free(level):
            await asyncio.sleep(POLL_SECONDS)
        self._note()

    async def run(self, factory: Callable[[], Awaitable]):
        level = self.level()
        if level <= INTERACTIVE:
            return await factory()
        while True:
            await self.wait_turn(level)
            async with self._lock():
                if not self.free(level):
                    continue
                job = asyncio.ensure_future(factory())
                self.running.add(job)
                try:
                    return await job
                except asyncio.CancelledError:
                    current = asyncio.current_task()
                    outer = current is not None and current.cancelling() > 0
                    if job not in self.stopped or outer:
                        raise
                    self.preempted += 1
                finally:
                    self.running.discard(job)
                    self.stopped.discard(job)

    def _note(self) -> None:
        paused = not self.free(BACKGROUND)
        if paused != self.paused:
            self.paused = paused
            log.info("Background work %s", "paused: the person is talking" if paused else "resumed: the brain is free")


scheduler = Scheduler()
