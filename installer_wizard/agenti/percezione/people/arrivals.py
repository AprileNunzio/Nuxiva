import threading
import time

WINDOW = 600.0
MAX_ITEMS = 6
_lock = threading.Lock()
_items: list[dict] = []


def record(slug: str, name: str, away: float, now: float | None = None) -> None:
    now = time.time() if now is None else now
    with _lock:
        _items[:] = [a for a in _items if a["slug"] != slug and now - a["at"] < WINDOW]
        _items.append({"slug": str(slug)[:64], "name": str(name)[:60], "away": round(max(0.0, float(away)), 1), "at": round(now, 1)})
        del _items[:-MAX_ITEMS]


def recent(now: float | None = None) -> list[dict]:
    now = time.time() if now is None else now
    with _lock:
        return [dict(a) for a in reversed(_items) if now - a["at"] < WINDOW]


def clear() -> None:
    with _lock:
        _items.clear()
