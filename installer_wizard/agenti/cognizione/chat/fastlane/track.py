import threading

ALPHA = 0.15
MIN_SAMPLES = 8
MAX_ESCALATION = 0.7
_lock = threading.Lock()
_state = {"rate": 0.0, "samples": 0}


def record(escalated: bool) -> None:
    with _lock:
        _state["rate"] += ALPHA * ((1.0 if escalated else 0.0) - _state["rate"])
        _state["samples"] += 1


def worthwhile() -> bool:
    with _lock:
        return _state["samples"] < MIN_SAMPLES or _state["rate"] < MAX_ESCALATION


def reset() -> None:
    with _lock:
        _state.update(rate=0.0, samples=0)
