import re
import time
import uuid

from config import ETC_DIR, STATE_DIR
from sealed import SealedFile
from state import store

CAM_DIR = STATE_DIR / "cameras"
REGISTRY = SealedFile(CAM_DIR / "registry.vault", ETC_DIR / "cameras.key")
KINDS = ("webcam", "rtsp", "rtsps", "onvif", "hikvision")
RETENTIONS = (5, 15, 60, 240, 1440, 4320, 10080, 43200)
_URL_RE = re.compile(r"^(?:rtsp|rtsps|http|https)://[^\s]{3,300}$", re.I)
_DEV_RE = re.compile(r"^(?:/dev/video\d+|\d+)$")
_DEVICE_RE = re.compile(r"^[0-9A-Za-z\-]{1,8}:[0-9A-Za-z\-]{1,8}@[\w.:\-]{1,80}$")


class Cameras:
    def __init__(self) -> None:
        CAM_DIR.mkdir(parents=True, exist_ok=True)
        self.items: dict = {}
        try:
            self.items = REGISTRY.load() or {}
        except Exception:
            self.items = {}
        self.publish()

    def save(self) -> None:
        REGISTRY.save(self.items)
        self.publish()

    def publish(self) -> None:
        recording = [c["id"] for c in self.items.values() if self._recording(c)]
        store.cameras = {"total": len(self.items), "recording": len(recording),
                         "nodes": sorted({c.get("node", "") for c in self.items.values() if c.get("node")})}
        store.touch()

    @staticmethod
    def _recording(c: dict) -> bool:
        return bool(c.get("enabled") and c.get("record") and c.get("consent"))

    def _validate(self, body: dict, base: dict) -> dict:
        name = " ".join(str(body.get("name", base.get("name", ""))).split())[:60]
        if not name:
            raise ValueError("Nome mancante")
        kind = body.get("kind", base.get("kind", "rtsp"))
        if kind not in KINDS:
            raise ValueError("Tipo non valido")
        url = str(body.get("url", base.get("url", ""))).strip()
        if kind == "webcam":
            if not _DEV_RE.match(url or "0"):
                url = "0"
        elif not _URL_RE.match(url):
            raise ValueError("URL della telecamera non valido")
        elif kind == "rtsps" and not url.lower().startswith("rtsps://"):
            raise ValueError("Per RTSPS usa un indirizzo rtsps://")
        preview = str(body.get("preview_url", base.get("preview_url", "")) or "").strip()
        if kind == "webcam" or not preview:
            preview = ""
        elif not _URL_RE.match(preview) or (kind == "rtsps" and not preview.lower().startswith("rtsps://")):
            raise ValueError("URL del flusso secondario non valido")
        retention = int(body.get("retention_min", base.get("retention_min", 5)))
        if retention not in RETENTIONS:
            retention = 5
        device_id = str(body.get("device_id", base.get("device_id", "")))
        room = str(body.get("room", base.get("room", "")) or "")[:40]
        brand = str(body.get("brand", base.get("brand", "")) or "")[:40]
        return {"name": name, "kind": kind, "url": url, "preview_url": preview, "node": str(body.get("node", base.get("node", "")))[:60],
                "device_id": device_id if kind == "webcam" and _DEVICE_RE.fullmatch(device_id) else "",
                "retention_min": retention, "room": room, "brand": brand,
                "enabled": bool(body.get("enabled", base.get("enabled", True))),
                "record": bool(body.get("record", base.get("record", True))),
                "consent": bool(body.get("consent", base.get("consent", True)))}

    def add(self, body: dict) -> dict:
        data = self._validate(body, {})
        cid = uuid.uuid4().hex[:8]
        cam = {"id": cid, "created": time.time(), **data}
        self.items[cid] = cam
        self.save()
        store.event("INFO", f"Telecamera aggiunta: {cam['name']} ({cam['kind']})", "cameras")
        return cam

    def update(self, cid: str, body: dict) -> dict:
        if cid not in self.items:
            raise KeyError(cid)
        cam = self.items[cid]
        cam.update(self._validate(body, cam))
        self.save()
        return cam

    def delete(self, cid: str) -> None:
        if self.items.pop(cid, None) is None:
            raise KeyError(cid)
        self.save()
        store.event("INFO", f"Telecamera rimossa: {cid}", "cameras")

    @staticmethod
    def _safe(c: dict) -> dict:
        out = {k: v for k, v in c.items() if k not in ("url", "preview_url")}
        out["recording"] = Cameras._recording(c)
        out["has_url"] = bool(c.get("url"))
        out["has_preview"] = bool(c.get("preview_url"))
        return out

    def listing(self) -> dict:
        return {"cameras": [self._safe(c) for c in sorted(self.items.values(), key=lambda x: x.get("created", 0))],
                "kinds": list(KINDS), "retentions": list(RETENTIONS)}


cameras = Cameras()
