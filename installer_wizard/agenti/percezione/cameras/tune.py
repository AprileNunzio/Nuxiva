import json
import os
import subprocess
from pathlib import Path
from urllib.parse import unquote, urlsplit

from agenti.cameras import wizard, wizard_runner
from agenti.cameras.cameras import cameras

APPLY = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-cam-apply"
TIMEOUT = 30
TOPICS = {"bitrate": "bitrate_kbps", "fps": "fps"}


class TuneError(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def access(cam_id: str) -> dict:
    cam = cameras.items.get(cam_id)
    if not cam or cam.get("kind") == "webcam":
        raise TuneError("cam.tune.unsupported")
    parts = urlsplit(str(cam.get("url") or ""))
    if not parts.hostname:
        raise TuneError("cam.tune.unsupported")
    try:
        request = wizard.clean_request(parts.hostname, unquote(parts.username or ""), unquote(parts.password or ""), 0)
    except wizard.WizardError as exc:
        raise TuneError(exc.code) from exc
    return {**request, "networks": wizard.networks(), "own_addrs": wizard.own_addresses(), "allow_basic_plain": False}


def plan(advice: list) -> dict[str, dict]:
    changes: dict[str, dict] = {}
    for item in advice if isinstance(advice, list) else []:
        key = TOPICS.get(str(item.get("topic")))
        stream = str(item.get("stream") or "")
        if key and stream and isinstance(item.get("wanted"), int):
            changes.setdefault(stream, {})[key] = item["wanted"]
    return changes


def apply(request: dict, profile: str, change: dict) -> dict:
    body = json.dumps({**request, "profile": profile, **change})
    try:
        out = subprocess.run([str(APPLY)], input=body, capture_output=True, text=True, timeout=TIMEOUT, check=False)
        data = json.loads(out.stdout)
    except (OSError, ValueError, subprocess.SubprocessError):
        return {"error": "cam.tune.failed"}
    return data if isinstance(data, dict) else {"error": "cam.tune.failed"}


def run(cam_id: str, dry: bool = False) -> dict:
    request = access(cam_id)
    found = wizard_runner.run(request, lambda event: None)
    result = found.get("result")
    if not isinstance(result, dict):
        raise TuneError(str(found.get("error") or "cam.tune.failed"))
    changes = plan(result.get("advice"))
    if dry or not changes:
        return {"changes": changes, "applied": []}
    if not APPLY.exists():
        raise TuneError("cam.engine.missing")
    applied = []
    for profile, change in changes.items():
        outcome = apply(request, profile, change)
        applied.append({"profile": profile, **(outcome.get("result") or {"error": outcome.get("error", "cam.tune.failed")})})
    return {"changes": changes, "applied": applied}
