from collections import OrderedDict
from pathlib import Path
import re
import secrets
import threading
import time

MODES = ("particles", "realistic", "anatomy")
VIEW = ("zoom_in", "zoom_out", "rotate_left", "rotate_right", "rotate_up", "rotate_down", "reset", "explode", "collapse",
        "animate", "still")
TTL_SECONDS = 600.0
SUBJECT_MAX = 64
FINAL = ("designed", "exact", "catalog")
DEFAULT_DEVICE = "kiosk"
DEVICE_RE = re.compile(r"^[A-Za-z0-9_.:-]{1,64}$")
ASSET_TOKEN_RE = re.compile(r"^[0-9a-f]{24}$")
MAX_PROJECT_ASSETS = 32


def _sanitize_device(device: str | None) -> str:
    raw = str(device or "").strip()
    if raw in ("admin", "selftest"):
        return DEFAULT_DEVICE
    if raw and DEVICE_RE.match(raw):
        return raw
    return DEFAULT_DEVICE


def _context_device() -> str:
    try:
        from agenti.chat.context import device as ctx_device
        return _sanitize_device(ctx_device.get())
    except Exception:
        return DEFAULT_DEVICE


class Session:

    def __init__(self, clock=time.time) -> None:
        self.clock = clock
        self.lock = threading.Lock()
        self._devices: dict[str, dict] = {DEFAULT_DEVICE: self._empty()}
        self._assets: OrderedDict[str, Path] = OrderedDict()

    @staticmethod
    def _empty() -> dict:
        return {"id": "", "subject": "", "mode": "particles", "status": "idle", "source": "", "reason": "", "scene": None,
                "command": {"seq": 0, "name": ""}, "progress": {"key": "", "params": {}}, "animate": True, "until": 0.0, "updated_at": 0.0}

    def _key(self, device: str | None = None) -> str:
        return _sanitize_device(device) if device is not None else _context_device()

    def _slot(self, device: str | None = None) -> dict:
        key = self._key(device)
        if key not in self._devices:
            self._devices[key] = self._empty()
        return self._devices[key]

    @property
    def data(self) -> dict:
        return self._slot()

    @data.setter
    def data(self, value: dict) -> None:
        self._devices[self._key()] = value

    def _touch(self, slot: dict) -> None:
        now = self.clock()
        slot["until"] = now + TTL_SECONDS
        slot["updated_at"] = round(now, 3)

    def _find_by_id(self, session_id: str) -> dict | None:
        for slot in self._devices.values():
            if slot["id"] == session_id:
                return slot
        return None

    def register_asset(self, path: Path) -> str:
        resolved = Path(path).resolve()
        if not resolved.is_file() or resolved.suffix.lower() != ".glb":
            raise ValueError("holo_invalid_asset")
        with self.lock:
            for existing_token, existing_path in self._assets.items():
                if existing_path == resolved:
                    self._assets.move_to_end(existing_token)
                    return f"/api/hands/display/holo/project_asset/{existing_token}"
            token = secrets.token_hex(12)
            self._assets[token] = resolved
            while len(self._assets) > MAX_PROJECT_ASSETS:
                self._assets.popitem(last=False)
        return f"/api/hands/display/holo/project_asset/{token}"

    def asset_path(self, token: str) -> Path | None:
        if not isinstance(token, str) or not ASSET_TOKEN_RE.match(token):
            return None
        with self.lock:
            path = self._assets.get(token)
        if path is None or not path.is_file():
            return None
        return path

    def begin(self, subject: str, mode: str = "particles", device: str | None = None) -> str:
        with self.lock:
            key = self._key(device)
            prev = self._devices.get(key) or self._empty()
            seq = prev["command"]["seq"]
            slot = self._empty()
            slot.update(id=secrets.token_hex(8), subject=str(subject or "").strip()[:SUBJECT_MAX],
                        mode=mode if mode in MODES else "particles", status="building", command={"seq": seq, "name": ""})
            self._touch(slot)
            self._devices[key] = slot
            return slot["id"]

    def scene_ready(self, session_id: str, scene: dict, source: str) -> bool:
        with self.lock:
            slot = self._find_by_id(session_id)
            if slot is None or (slot["source"] in FINAL and source not in FINAL):
                return False
            slot.update(scene=scene, source=source, status="ready" if source in FINAL else "refining", reason="")
            slot["updated_at"] = round(self.clock(), 3)
            return True

    def progress(self, session_id: str, key: str, **params) -> None:
        clean = {k: (v if isinstance(v, (int, float)) else str(v)[:SUBJECT_MAX]) for k, v in params.items()}
        with self.lock:
            slot = self._find_by_id(session_id)
            if slot is None:
                return
            slot["progress"] = {"key": str(key)[:24], "params": clean}
            slot["updated_at"] = round(self.clock(), 3)

    def failed(self, session_id: str, reason: str) -> None:
        with self.lock:
            slot = self._find_by_id(session_id)
            if slot is None:
                return
            slot.update(status="draft_only" if slot["scene"] else "failed", reason=str(reason)[:80])
            slot["updated_at"] = round(self.clock(), 3)

    def rename(self, session_id: str, subject: str) -> None:
        with self.lock:
            slot = self._find_by_id(session_id)
            if slot is None:
                return
            slot["subject"] = str(subject or "").strip()[:SUBJECT_MAX]
            self._touch(slot)

    def active(self, device: str | None = None) -> bool:
        with self.lock:
            slot = self._slot(device)
            return bool(slot["id"]) and slot["until"] > self.clock()

    def active_devices(self) -> list[str]:
        now = self.clock()
        with self.lock:
            return sorted(k for k, slot in self._devices.items() if slot["id"] and slot["until"] > now)

    def set_mode(self, mode: str, device: str | None = None) -> None:
        if mode not in MODES:
            raise ValueError(f"holo_bad_mode:{mode}")
        with self.lock:
            slot = self._slot(device)
            slot["mode"] = mode
            self._touch(slot)

    def command(self, name: str, device: str | None = None) -> None:
        if name not in VIEW:
            raise ValueError(f"holo_bad_command:{name}")
        with self.lock:
            slot = self._slot(device)
            if name in ("animate", "still"):
                slot["animate"] = name == "animate"
            slot["command"] = {"seq": slot["command"]["seq"] + 1, "name": name}
            self._touch(slot)

    def close(self, device: str | None = None) -> None:
        with self.lock:
            key = self._key(device)
            prev = self._devices.get(key) or self._empty()
            seq = prev["command"]["seq"]
            slot = self._empty()
            slot["command"] = {"seq": seq, "name": ""}
            slot["updated_at"] = round(self.clock(), 3)
            self._devices[key] = slot

    def brief(self, device: str | None = None) -> dict:
        out = self.snapshot(device=device)
        out["scene"] = None
        return out

    def snapshot(self, device: str | None = None) -> dict:
        with self.lock:
            key = self._key(device)
            slot = self._devices.get(key) or self._empty()
            live = bool(slot["id"]) and slot["until"] > self.clock()
            out = {k: v for k, v in slot.items() if k != "until"}
            out["device"] = key
            out["command"] = dict(slot["command"])
            out["progress"] = {"key": slot["progress"]["key"], "params": dict(slot["progress"]["params"])}
            out["active"] = live
            if not live:
                out.update(scene=None, mode="particles")
            return out


session = Session()
