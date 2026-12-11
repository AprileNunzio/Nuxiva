import json
import os
from pathlib import Path
from typing import Any, Dict, Mapping, Optional

from server.features.agent_tools.native_bin import NativeFailure, run_json_binary

APPS = ("godot", "unity", "unreal", "blender", "autocad", "archicad", "freecad", "krita", "ffmpeg")
OPS = ("probe", "create_project", "build_scene", "inspect", "import", "export", "render", "drawing", "query", "convert", "media", "model")
MODES = ("plan", "run")
MAX_REQUEST_BYTES = 512 * 1024
ENV_KEEP = (
    "SYSTEMROOT", "WINDIR", "SYSTEMDRIVE", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "PROGRAMDATA",
    "PROGRAMFILES", "COMPUTERNAME", "USERNAME", "HOME", "LANG", "PATH", "XDG_RUNTIME_DIR", "TEMP", "TMP",
    "DISPLAY", "WAYLAND_DISPLAY", "XAUTHORITY",
)
REPO_ROOT = Path(__file__).resolve().parents[4]


class BridgeFailure(Exception):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


def default_binary(configured: str) -> str:
    if configured:
        return configured
    if os.name == "nt":
        return str(REPO_ROOT / "native" / "target" / "release" / "nuxiva-app-bridge.exe")
    return "/opt/nuxiva-native/bin/nuxiva-app-bridge"


def default_config(configured: str, data_dir: str) -> str:
    return configured or os.path.abspath(os.path.join(data_dir, "app_bridge.json"))


def child_env(config_path: str, source: Optional[Mapping[str, str]] = None) -> Dict[str, str]:
    base = os.environ if source is None else source
    env = {k: v for k, v in base.items() if k.upper() in ENV_KEEP}
    env["NUXIVA_APP_BRIDGE_CONFIG"] = config_path
    return env


def build_request(app: Any, project: Any, op: Any, mode: Any) -> Dict[str, Any]:
    if app not in APPS:
        raise BridgeFailure("app.unknown")
    if mode not in MODES:
        raise BridgeFailure("app.mode")
    if not isinstance(project, dict) or set(project) != {"grant", "path"}:
        raise BridgeFailure("app.project")
    if not all(isinstance(project[k], str) and project[k] for k in ("grant", "path")):
        raise BridgeFailure("app.project")
    if not isinstance(op, dict) or op.get("op") not in OPS:
        raise BridgeFailure("app.op")
    request = {"app": app, "project": project, "op": op, "mode": mode}
    if len(json.dumps(request).encode("utf-8")) > MAX_REQUEST_BYTES:
        raise BridgeFailure("app.request_too_large")
    return request


async def call_bridge(binary: str, config_path: str, request: Dict[str, Any], timeout: float) -> Dict[str, Any]:
    if not os.path.isabs(config_path) or not os.path.isfile(config_path):
        raise BridgeFailure("app.config_missing")
    try:
        return await run_json_binary(
            binary,
            json.dumps(request).encode("utf-8"),
            timeout,
            env=child_env(config_path),
            max_reply=2 * 1024 * 1024,
        )
    except NativeFailure as failure:
        raise BridgeFailure(failure.code)
