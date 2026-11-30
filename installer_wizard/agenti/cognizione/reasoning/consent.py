import json
import re
import time

from agenti.authz.principal import acting
from agenti.chat import context
from agenti.reasoning import state

TTL = 60.0
PART = re.compile(r"[A-Za-z0-9_.:@-]{1,64}")
_pending: dict[str, dict] = {}


def who() -> str | None:
    principal, device, voice = acting().slug, context.device.get(), context.voice.get()
    if not PART.fullmatch(principal or "") or not PART.fullmatch(device or ""):
        return None
    if voice and not PART.fullmatch(voice):
        return None
    return json.dumps({"principal": principal, "device": device, "voice": voice or None})


def _sweep(now: float) -> None:
    for key in [k for k, row in _pending.items() if now - row["at"] > TTL]:
        del _pending[key]


def hold(row: dict, now: float | None = None) -> None:
    now = time.time() if now is None else now
    _sweep(now)
    _pending[context.session_key()] = {**row, "at": now}


def waiting(now: float | None = None) -> dict | None:
    _sweep(time.time() if now is None else now)
    return _pending.get(context.session_key())


def take() -> dict | None:
    return _pending.pop(context.session_key(), None)


def decide(row: dict, approve: bool) -> list[str]:
    asker = who()
    if asker is None:
        return [str(c) for c in row["consents"]]
    failed = []
    for consent_id in row["consents"]:
        try:
            state.engine().consent_decide(consent_id, asker, approve, state.now_ms())
        except ValueError as exc:
            failed.append(str(exc))
    return failed


def clear() -> None:
    _pending.clear()
