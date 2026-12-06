import itertools
import re
import threading
import time

from state import store

VIEWS = ("galaxy", "project", "close")
TTL_SECONDS = 30.0
DEFAULT_DEVICE = "kiosk"
DEVICE_RE = re.compile(r"^[A-Za-z0-9_.:-]{1,64}$")


def _clean_device(device: str | None) -> str:
    raw = str(device or "").strip()
    if raw in ("admin", "selftest"):
        return DEFAULT_DEVICE
    if raw and DEVICE_RE.match(raw):
        return raw
    return DEFAULT_DEVICE


def _ctx_device() -> str:
    try:
        from agenti.chat.context import device as ctx_device
        return _clean_device(ctx_device.get())
    except Exception:
        return DEFAULT_DEVICE


def _ctx_owner() -> str | None:
    try:
        from agenti.desktop import ownership
        return ownership.current()
    except Exception:
        return None


class DisplayIntent:
    def __init__(self) -> None:
        self._lock = threading.Lock()
        self._seq = itertools.count(1)
        self._by_device: dict[str, dict] = {}

    def push(self, view: str, project_id: str = "", device: str | None = None, owner: str | None = None) -> dict:
        if view not in VIEWS:
            raise ValueError(view)
        key = _clean_device(device) if device is not None else _ctx_device()
        who = owner if owner is not None else _ctx_owner()
        with self._lock:
            entry = {"seq": next(self._seq), "view": view, "id": project_id, "device": key, "at": time.time()}
            if who:
                entry["owner"] = who
            self._by_device[key] = entry
            pushed = dict(entry)
        store.touch()
        return pushed

    def current(self, device: str | None = None) -> dict | None:
        key = _clean_device(device) if device is not None else _ctx_device()
        with self._lock:
            entry = self._by_device.get(key)
            if entry is None or time.time() - entry["at"] > TTL_SECONDS:
                return None
            return dict(entry)

    def for_device(self, device: str) -> dict | None:
        return self.current(device=device)

    def all_current(self) -> dict[str, dict]:
        now = time.time()
        with self._lock:
            return {k: dict(v) for k, v in self._by_device.items() if now - v["at"] <= TTL_SECONDS}


intent = DisplayIntent()
