import json
import re
from functools import lru_cache
from pathlib import Path

FOLDER = Path(__file__).resolve().parent / "toolchains"
ID = re.compile(r"[a-z][a-z0-9_]{2,31}")
ENV_KEY = re.compile(r"[A-Z][A-Z0-9_]{1,31}")
HOST_KEYS = frozenset({"RUSTUP_HOME", "CARGO_HOME"})
RELATIVE = re.compile(r"[A-Za-z0-9][A-Za-z0-9._/-]{0,63}")
FIELDS = frozenset({"id", "binary", "argv", "entry", "env", "env_host", "needs_file", "prepare", "then"})


class ToolchainError(ValueError):
    pass


def _relative(value: object) -> str:
    text = str(value)
    if not RELATIVE.fullmatch(text) or ".." in text.split("/"):
        raise ToolchainError("toolchain_bad_path")
    return text


def validate(raw: object) -> dict:
    if not isinstance(raw, dict) or not set(raw) <= FIELDS:
        raise ToolchainError("toolchain_bad_shape")
    ident, binary = raw.get("id"), raw.get("binary")
    argv = raw.get("argv")
    if not isinstance(ident, str) or not ID.fullmatch(ident) or not isinstance(binary, str) or "/" in binary or not binary:
        raise ToolchainError("toolchain_bad_id")
    if not isinstance(argv, list) or not argv or not all(isinstance(a, str) and len(a) <= 200 for a in argv):
        raise ToolchainError("toolchain_bad_argv")
    env = raw.get("env", {})
    host = raw.get("env_host", [])
    if not isinstance(env, dict) or not all(ENV_KEY.fullmatch(k) and isinstance(v, str) for k, v in env.items()):
        raise ToolchainError("toolchain_bad_env")
    if not isinstance(host, list) or not set(host) <= HOST_KEYS:
        raise ToolchainError("toolchain_bad_host_env")
    entry = raw.get("entry", "")
    if entry and not re.fullmatch(r"\.[a-z0-9]{1,6}", str(entry)):
        raise ToolchainError("toolchain_bad_entry")
    return {
        "id": ident, "binary": binary, "argv": list(argv), "entry": str(entry), "env": dict(env), "env_host": list(host),
        "needs_file": _relative(raw["needs_file"]) if raw.get("needs_file") else "",
        "prepare": [_relative(p) for p in raw.get("prepare", [])], "then": [_relative(t) for t in raw.get("then", [])],
    }


@lru_cache(maxsize=1)
def load() -> dict[str, dict]:
    found: dict[str, dict] = {}
    for path in sorted(FOLDER.glob("*.json")):
        item = validate(json.loads(path.read_text(encoding="utf-8")))
        if item["id"] != path.stem or item["id"] in found:
            raise ToolchainError("toolchain_name_mismatch")
        found[item["id"]] = item
    return found
