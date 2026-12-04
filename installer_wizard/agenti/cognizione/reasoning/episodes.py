import hashlib
import json
import logging
import threading
import time

import native_core

from agenti.reasoning import state

log = logging.getLogger("nuxiva.reasoning.episodes")
WINDOW_S = 600
_lock = threading.Lock()
_books: dict = {}
_pending: dict | None = None


def _day() -> int:
    return int(time.time() // 86400)


def path():
    return state.ROOT / "episodes.json"


def book():
    target = path()
    with _lock:
        if target not in _books:
            factory = native_core.symbol("RustEpisodeBook")
            if factory is None:
                raise state.Unavailable("native_unavailable")
            _books[target] = factory(state._read(target))
        return _books[target]


def shape_of(goal: dict) -> str:
    roles = sorted(str(e.get("role", "")) for e in goal.get("entities", []) if isinstance(e, dict))
    raw = "\0".join([str(goal.get("intent", "")), *roles])
    return hashlib.blake2b(raw.encode(), digest_size=16).hexdigest()


def steps_of(report: dict, plan: dict) -> list[dict]:
    capability = {s["id"]: s.get("capability") for s in plan.get("steps", [])}
    out = []
    for step in report.get("steps", []):
        name = capability.get(step["step"])
        if name:
            out.append({"capability": name, "status": step["status"], "verified": step.get("evidence") == "verified"})
    return out


def _record(steps: list[dict], follow_up: str, shape: str) -> None:
    current = book()
    for step in steps:
        try:
            current.record(step["capability"], step["status"], follow_up, step["verified"], shape, _day())
        except ValueError as exc:
            log.warning("Episodio scartato: %s", exc)
    state._write(path(), current.snapshot())


def resolve(next_shape: str | None) -> None:
    global _pending
    with _lock:
        pending, _pending = _pending, None
    if pending is None:
        return
    fresh = time.time() - pending["at"] <= WINDOW_S
    if not fresh or next_shape is None:
        follow_up = "silent"
    elif next_shape == pending["shape"]:
        follow_up = "redone"
    else:
        follow_up = "accepted"
    try:
        _record(pending["steps"], follow_up, pending["shape"])
    except (state.Unavailable, OSError, ValueError) as exc:
        log.warning("Episodi non salvati: %s", exc)


def begin(report: dict, plan: dict, shape: str) -> None:
    global _pending
    steps = steps_of(report, plan)
    if not steps:
        return
    with _lock:
        _pending = {"steps": steps, "shape": shape, "at": time.time()}


def learning() -> list[dict]:
    return json.loads(book().ready(_day()))


def retried(report: dict, plan: dict, shape: str) -> None:
    steps = steps_of(report, plan)
    if not steps:
        return
    try:
        _record(steps, "redone", shape)
    except (state.Unavailable, OSError, ValueError) as exc:
        log.warning("Episodi non salvati: %s", exc)
