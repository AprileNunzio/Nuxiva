import hashlib
import threading
import time

TTL = 24 * 3600.0
MAX_ITEMS = 64
MAX_BYTES = 600 * 1024
_LOCK = threading.Lock()
_ITEMS: dict[str, tuple[float, str, str]] = {}


def _cap(text: str) -> str:
    raw = text.encode("utf-8")[:MAX_BYTES]
    return raw.decode("utf-8", "ignore")


def keep(url: str, text: str, now: float | None = None) -> str:
    now = time.time() if now is None else now
    body = _cap(str(text or ""))
    digest = hashlib.sha256(body.encode("utf-8")).hexdigest()
    with _LOCK:
        for key in [k for k, (at, _, _) in _ITEMS.items() if now - at > TTL]:
            del _ITEMS[key]
        if url not in _ITEMS and len(_ITEMS) >= MAX_ITEMS:
            del _ITEMS[min(_ITEMS, key=lambda k: _ITEMS[k][0])]
        _ITEMS[url] = (now, body, digest)
    return digest


def get(url: str, now: float | None = None) -> str:
    now = time.time() if now is None else now
    with _LOCK:
        found = _ITEMS.get(url)
    if found is None or now - found[0] > TTL:
        return ""
    return found[1]


def clear() -> None:
    with _LOCK:
        _ITEMS.clear()
