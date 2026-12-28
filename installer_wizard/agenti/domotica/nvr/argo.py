import json
import os
import re
import subprocess
import time

from config import STATE_DIR

NATIVE = os.path.join(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native"), "bin", "nuxiva-argo")
STATE = STATE_DIR / "nvrd" / "argo"
STATUS_MAX_AGE_S = 30.0
TIMEOUT = 10.0
MAX_BODY = 4096
MODES = ("balanced", "saver", "accuracy")
LANGUAGES = ("it", "en", "fr", "es")
TOKEN = re.compile(r"^\d{6,12}:[A-Za-z0-9_-]{30,60}$")
CHAT = re.compile(r"^-?\d{1,20}$")


class ArgoError(Exception):
    def __init__(self, code: str, status: int = 400) -> None:
        super().__init__(code)
        self.code = code
        self.status = status


def available() -> bool:
    return os.path.exists(NATIVE)


def _run(args: list[str], stdin: str | None = None) -> dict:
    if not available():
        raise ArgoError("nvr.argo.unavailable", 503)
    try:
        out = subprocess.run([NATIVE, *args], input=stdin, capture_output=True, text=True, timeout=TIMEOUT, check=False)
    except (OSError, subprocess.SubprocessError):
        raise ArgoError("nvr.argo.failed", 502)
    if out.returncode != 0:
        raise ArgoError("nvr.settings.invalid" if "settings" in out.stderr else "nvr.argo.failed")
    try:
        data = json.loads(out.stdout)
    except ValueError:
        raise ArgoError("nvr.argo.failed", 502)
    return data if isinstance(data, dict) else {}


def status() -> dict:
    path = STATE / "status.json"
    try:
        data = json.loads(path.read_text())
    except (OSError, ValueError):
        return {"running": False, "profile": None, "events": {}}
    fresh = time.time() * 1000 - float(data.get("updated_ms", 0)) < STATUS_MAX_AGE_S * 1000
    return {"running": fresh, "profile": data.get("profile"), "events": data.get("events", {})}


def get_settings() -> dict:
    return _run(["settings-show", "--state", str(STATE)])


def clean_patch(body: object) -> dict:
    if not isinstance(body, dict):
        raise ArgoError("nvr.settings.invalid")
    allowed = {"mode": MODES, "language": LANGUAGES}
    flags = ("biometrics", "nuxiva_integration", "mqtt", "telegram_enabled")
    out: dict = {}
    for key, value in body.items():
        if key in allowed and value in allowed[key]:
            out[key] = value
        elif key in flags and isinstance(value, bool):
            out[key] = value
        elif key == "telegram_token" and isinstance(value, str) and (value == "" or TOKEN.fullmatch(value)):
            out[key] = value
        elif key == "telegram_chat" and isinstance(value, str) and (value == "" or CHAT.fullmatch(value)):
            out[key] = value
        else:
            raise ArgoError("nvr.settings.invalid")
    return out


def set_settings(body: object) -> dict:
    patch = clean_patch(body)
    return _run(["settings-set", "--state", str(STATE)], json.dumps(patch))


def list_events(limit: int = 50) -> list:
    if not isinstance(limit, int) or isinstance(limit, bool) or not 1 <= limit <= 200:
        raise ArgoError("nvr.limit.invalid")
    return _run(["events", "--state", str(STATE), str(limit)]).get("events", [])


def search(text: object, limit: int = 50, offset_min: int = 0) -> list:
    if not isinstance(text, str) or not text.strip() or len(text) > 256:
        raise ArgoError("nvr.search.invalid")
    if not isinstance(limit, int) or isinstance(limit, bool) or not 1 <= limit <= 200:
        raise ArgoError("nvr.limit.invalid")
    request = {"text": text, "now_ms": int(time.time() * 1000), "offset_min": max(-840, min(840, int(offset_min))), "limit": limit}
    return _run(["search", "--state", str(STATE)], json.dumps(request)).get("hits", [])
