import json
import os
import re
import subprocess
import threading
import time
from pathlib import Path

from config import STATE_DIR

NATIVE = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin"
RULES_BIN = NATIVE / "nuxiva-cam-rules"
FILE = STATE_DIR / "cameras" / "scene.json"
MODES = ("disarmed", "home", "away", "night")
KINDS = ("motion", "person", "face", "vehicle", "plate", "animal", "package", "object", "sound", "line", "zone", "tamper", "offline", "online", "caption", "fall", "cry", "covered", "visitor", "parked")
SLUG = re.compile(r"[^a-z0-9_-]+")
TIMEOUT = 5.0
MAX_BODY = 2_000_000
MAX_WORKERS = 4

_lock = threading.Lock()
_slots = threading.BoundedSemaphore(MAX_WORKERS)


class SceneError(Exception):
    def __init__(self, code: str, status: int = 400) -> None:
        super().__init__(code)
        self.code = code
        self.status = status


def slug(raw: str, limit: int = 40) -> str:
    return SLUG.sub("-", str(raw).lower()).strip("-")[:limit]


def _empty() -> dict:
    return {"mode": "disarmed", "rules": [], "state": {}}


def load() -> dict:
    try:
        data = json.loads(FILE.read_text())
    except (OSError, ValueError):
        return _empty()
    if not isinstance(data, dict) or data.get("mode") not in MODES or not isinstance(data.get("rules"), list):
        return _empty()
    state = data.get("state") if isinstance(data.get("state"), dict) else {}
    return {"mode": data["mode"], "rules": data["rules"], "state": state}


def save(data: dict) -> None:
    FILE.parent.mkdir(parents=True, exist_ok=True, mode=0o700)
    tmp = FILE.with_suffix(".tmp")
    fd = os.open(tmp, os.O_WRONLY | os.O_CREAT | os.O_TRUNC, 0o600)
    with os.fdopen(fd, "w") as handle:
        handle.write(json.dumps(data))
    os.replace(tmp, FILE)


def _call(args: list[str], payload: dict) -> object:
    body = json.dumps(payload)
    if len(body) > MAX_BODY:
        raise SceneError("rule.limits.exceeded")
    try:
        out = subprocess.run([str(RULES_BIN), *args], input=body, capture_output=True, text=True, timeout=TIMEOUT, check=False)
    except (OSError, subprocess.SubprocessError):
        raise SceneError("cam.engine.missing", 503)
    if out.returncode != 0:
        raise SceneError("rule.input.invalid" if out.returncode in (2, 3) else "cam.engine.failed", 400 if out.returncode in (2, 3) else 500)
    try:
        return json.loads(out.stdout)
    except ValueError:
        raise SceneError("cam.engine.failed", 500)


def problems(rules: list) -> list[dict]:
    result = _call(["validate"], {"rules": rules})
    return result if isinstance(result, list) else []


def set_rules(rules: list) -> dict:
    with _lock:
        found = problems(rules)
        if found:
            raise SceneError(found[0]["code"])
        data = load()
        data["rules"] = rules
        data["state"] = {k: v for k, v in data["state"].items() if any(r.get("id") == k for r in rules)}
        save(data)
        return data


def set_mode(mode: str) -> dict:
    if mode not in MODES:
        raise SceneError("rule.mode.invalid")
    with _lock:
        data = load()
        data["mode"] = mode
        save(data)
        return data


def minute_of_day(now: float | None = None) -> int:
    lt = time.localtime(now if now is not None else time.time())
    return lt.tm_hour * 60 + lt.tm_min


def occupied() -> bool:
    from agenti.automations.bus import bus
    return bool(bus.present())


def context(mode: str, now_ms: int) -> dict:
    return {"mode": mode, "occupied": occupied(), "minute_of_day": minute_of_day(now_ms / 1000), "now_ms": now_ms}


def scene_event(entry: dict) -> dict:
    kind = entry.get("kind") if entry.get("kind") in KINDS else "motion"
    text = " ".join(str(entry.get("text", "")).split())[:2000]
    label = " ".join(str(entry.get("name", "")).split())[:64] or kind
    return {"camera": slug(entry.get("source", "")) or "unknown", "room": slug(entry.get("room", "")), "kind": kind,
            "source": str(entry.get("origin", "camera")) if entry.get("origin") in ("camera", "detector", "audio", "sentinel", "user") else "camera",
            "label": label, "confidence": min(1.0, max(0.0, float(entry.get("confidence", 1.0)))), "at_ms": max(1, int(float(entry.get("at", time.time())) * 1000)),
            "zone": slug(entry.get("zone", "")), "bbox": None, "text": text, "clip": ""}


def evaluate(entry: dict) -> list[dict]:
    with _lock:
        data = load()
        if data["mode"] == "disarmed" or not data["rules"]:
            return []
        event = scene_event(entry)
        result = _call([], {"rules": data["rules"], "context": context(data["mode"], event["at_ms"]), "event": event, "state": data["state"]})
        if not isinstance(result, dict):
            return []
        data["state"] = result.get("state", {})
        save(data)
        return [dict(f, camera=event["camera"]) for f in result.get("fired", [])]


def registry_id(camera: str) -> str:
    from agenti.cameras.cameras import cameras
    wanted = camera.removeprefix("c-")
    return next((cid for cid in cameras.items if slug(cid) == wanted), "")


def dispatch(fired: dict) -> None:
    from agenti.automations.bus import bus
    from agenti.cameras import ptz
    from agenti.desktop.desk import desk
    for action in fired["actions"]:
        kind = action.get("type")
        if kind == "notify":
            desk.show("notice", {"icon": "📹", "title": fired["name"][:80], "text": action["text"][:400]}, key=f"scene:{fired['rule']}", ttl=180)
            bus.emit("camera.alert", {"rule": fired["rule"], "camera": fired["camera"], "text": action["text"]})
        elif kind == "automation":
            bus.emit(action["event"], {"rule": fired["rule"], "camera": fired["camera"]})
        elif kind == "agent":
            bus.emit("camera_agent", {"rule": fired["rule"], "camera": fired["camera"], "agent": action["agent"], "prompt": action["prompt"]})
        elif kind == "ptz":
            cid = registry_id(fired["camera"])
            if cid:
                ptz.goto_preset(cid, action["preset"])
        elif kind == "record":
            bus.emit("camera_record_request", {"camera": fired["camera"], "seconds": action["seconds"]})


def ingest(entry: dict) -> int:
    try:
        fired = evaluate(entry)
    except SceneError:
        return 0
    for item in fired:
        dispatch(item)
    return len(fired)


def ingest_async(entry: dict) -> None:
    if not RULES_BIN.exists() or not _slots.acquire(blocking=False):
        return

    def work() -> None:
        try:
            ingest(entry)
        finally:
            _slots.release()

    threading.Thread(target=work, daemon=True).start()
