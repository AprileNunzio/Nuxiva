import re
import secrets
import threading
import time

MAX_TIMERS = 12
MAX_SECONDS = 7 * 86400
KEEP_DONE = 90.0
LABEL = 60
_CONTROL = re.compile(r"[\x00-\x1f\x7f]")


def clean_label(raw) -> str:
    return " ".join(_CONTROL.sub(" ", str(raw or "")).split())[:LABEL]


def visible_to(item: dict, owner: str | None) -> bool:
    return not item.get("owner") or not owner or item["owner"] == owner


class Timers:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._items: dict[str, dict] = {}

    def add(self, seconds: float, label: str = "", now: float | None = None, owner: str | None = None) -> dict:
        now = time.time() if now is None else now
        if not isinstance(seconds, (int, float)) or isinstance(seconds, bool) or not 1 <= seconds <= MAX_SECONDS:
            raise ValueError("timer.duration")
        with self._lock:
            self._sweep(now)
            if sum(1 for t in self._items.values() if not t["done"]) >= MAX_TIMERS:
                raise OverflowError("timer.too_many")
            item = {"id": secrets.token_hex(4), "label": clean_label(label), "start": now, "end": now + float(seconds),
                    "done": False, "rang": False, "owner": owner or None}
            self._items[item["id"]] = item
            return dict(item)

    def cancel(self, which: str = "", now: float | None = None, owner: str | None = None) -> int:
        now = time.time() if now is None else now
        wanted = clean_label(which).lower()
        with self._lock:
            self._sweep(now)
            gone = [k for k, t in self._items.items() if not t["done"] and visible_to(t, owner)
                    and (not wanted or wanted in t["label"].lower() or k == wanted)]
            for k in gone:
                del self._items[k]
            return len(gone)

    def _sweep(self, now: float) -> None:
        for k in [k for k, t in self._items.items() if t["done"] and now - t["end"] > KEEP_DONE]:
            del self._items[k]

    def tick(self, now: float | None = None) -> tuple[list[dict], list[dict]]:
        now = time.time() if now is None else now
        with self._lock:
            rang = []
            for t in self._items.values():
                if not t["done"] and now >= t["end"]:
                    t["done"] = True
                if t["done"] and not t["rang"]:
                    t["rang"] = True
                    rang.append(dict(t))
            self._sweep(now)
            return sorted((dict(t) for t in self._items.values()), key=lambda t: t["end"]), rang

    def clear(self) -> None:
        with self._lock:
            self._items.clear()


timers = Timers()
