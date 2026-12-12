import json
import os
import subprocess
from pathlib import Path
from urllib.parse import unquote, urlsplit

from agenti.cameras import netguard
from agenti.cameras.wizard import networks, own_addresses

BIN = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-cam-ptz"
TIMEOUT = 12.0
ERRORS = {
    "cam.net.denied": "ptz_denied",
    "cam.net.unreachable": "ptz_failed",
    "cam.net.timeout": "ptz_failed",
    "cam.auth.failed": "ptz_auth_failed",
    "cam.auth.locked": "ptz_auth_failed",
    "cam.stream.none": "ptz_unsupported",
    "cam.input.invalid": "ptz_invalid",
}


def available() -> bool:
    return BIN.exists()


def access(cam: dict) -> dict | None:
    url = str(cam.get("url") or "")
    if not netguard.lan_url(url):
        return None
    parts = urlsplit(url)
    if not parts.hostname:
        return None
    return {"host": parts.hostname, "port": 0, "user": unquote(parts.username or ""), "password": unquote(parts.password or ""),
            "networks": networks(), "own_addrs": own_addresses(), "allow_basic_plain": False, "brand_hint": ""}


def run(cam: dict, command: dict, profile: str = "") -> dict:
    target = access(cam)
    if target is None:
        return {"ok": False, "error": "ptz_unavailable"}
    payload = json.dumps({"access": target, "profile": profile, "command": command})
    try:
        out = subprocess.run([str(BIN)], input=payload, capture_output=True, text=True, timeout=TIMEOUT, check=False)
        data = json.loads(out.stdout)
    except (OSError, ValueError, subprocess.SubprocessError):
        return {"ok": False, "error": "ptz_failed"}
    if not isinstance(data, dict):
        return {"ok": False, "error": "ptz_failed"}
    if not data.get("ok"):
        return {"ok": False, "error": ERRORS.get(str(data.get("error", "")), "ptz_failed")}
    return {"ok": True, "type": "onvif", "presets": data.get("presets", []), "token": data.get("token", "")}


def presets(cam: dict) -> list[dict]:
    result = run(cam, {"op": "presets"})
    return result["presets"] if result["ok"] else []


def resolve_preset(cam: dict, wanted: str) -> str:
    word = str(wanted).strip().lower()
    for row in presets(cam):
        if word in (str(row["token"]).lower(), str(row["name"]).lower()):
            return row["token"]
    return ""
