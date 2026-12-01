import time

from agenti.chat import context

TTL = 120.0
_deferred: dict[str, dict] = {}


def _consent() -> object | None:
    from agenti.reasoning import consent
    return consent.waiting()


def _home() -> object | None:
    from agenti.home_assistant.home import brain
    pending = brain.pending
    return pending if pending and time.time() < pending.get("until", 0) else None


PROBES = (_consent, _home)


def snapshot() -> tuple[int, ...]:
    marks = []
    for probe in PROBES:
        try:
            found = probe()
        except ImportError:
            found = None
        marks.append(id(found) if found is not None else 0)
    return tuple(marks)


def raised(before: tuple[int, ...]) -> bool:
    return any(now and now != then for now, then in zip(snapshot(), before))


def holding() -> bool:
    return any(snapshot())


def defer(tasks: list[dict], blocked: set[int]) -> None:
    _sweep()
    _deferred[context.session_key()] = {"at": time.monotonic(), "tasks": tasks, "blocked": sorted(blocked)}


def take() -> dict | None:
    _sweep()
    return _deferred.pop(context.session_key(), None)


def waiting() -> bool:
    _sweep()
    return context.session_key() in _deferred


def _sweep() -> None:
    now = time.monotonic()
    for key in [k for k, row in _deferred.items() if now - row["at"] > TTL]:
        del _deferred[key]


def clear() -> None:
    _deferred.clear()
