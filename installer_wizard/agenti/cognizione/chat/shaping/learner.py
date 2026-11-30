import threading

ALPHA = 0.2
MAX_DEVICES = 64
_lock = threading.Lock()
_rates: dict[str, dict[str, float]] = {}
_flags: dict[str, bool] = {}


def _slot(device: str) -> dict[str, float]:
    key = str(device or "")[:64]
    if key not in _rates and len(_rates) >= MAX_DEVICES:
        _rates.pop(next(iter(_rates)))
    return _rates.setdefault(key, {"interrupt": 0.0, "followup": 0.0})


def flag_interrupt(device: str) -> None:
    with _lock:
        _flags[str(device or "")[:64]] = True


def note_turn(device: str, followup: bool) -> None:
    key = str(device or "")[:64]
    with _lock:
        slot = _slot(key)
        interrupted = _flags.pop(key, False)
        slot["interrupt"] += ALPHA * ((1.0 if interrupted else 0.0) - slot["interrupt"])
        slot["followup"] += ALPHA * ((1.0 if followup else 0.0) - slot["followup"])


def rates(device: str) -> tuple[float, float]:
    with _lock:
        slot = _rates.get(str(device or "")[:64])
        return (slot["interrupt"], slot["followup"]) if slot else (0.0, 0.0)


def reset() -> None:
    with _lock:
        _rates.clear()
        _flags.clear()
