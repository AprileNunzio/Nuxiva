import os
import threading
from dataclasses import dataclass

from agenti.voices import languages

ALPHA = 0.25
FLOOR = 0.35
PRIOR = 0.8
MAX_TRACKED = 128
_lock = threading.Lock()
_reliability: dict[str, float] = {}


@dataclass(frozen=True)
class Route:
    translate_in: bool
    translate_out: bool
    reason: str


def routing_language() -> str:
    chosen = languages.base(os.environ.get("NUXIVA_PIVOT", ""))
    return chosen if chosen in languages.LANGS else languages.DEFAULT


def _floor() -> float:
    try:
        return min(0.95, max(0.0, float(os.environ.get("NUXIVA_TRANSLATION_FLOOR", FLOOR))))
    except ValueError:
        return FLOOR


def reliability(lang: str) -> float:
    with _lock:
        return _reliability.get(languages.base(lang), PRIOR)


def note(lang: str, ok: bool) -> None:
    key = languages.base(lang)
    if not key:
        return
    with _lock:
        if key not in _reliability and len(_reliability) >= MAX_TRACKED:
            _reliability.pop(next(iter(_reliability)))
        current = _reliability.get(key, PRIOR)
        _reliability[key] = current + ALPHA * ((1.0 if ok else 0.0) - current)


def decide(lang: str) -> Route:
    target = languages.base(lang)
    if target in ("", routing_language()):
        return Route(False, False, "native")
    if reliability(target) < _floor():
        return Route(False, False, "unreliable")
    return Route(True, True, "translate")


def reset() -> None:
    with _lock:
        _reliability.clear()
