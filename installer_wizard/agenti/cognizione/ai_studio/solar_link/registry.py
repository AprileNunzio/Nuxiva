import json
import os
from pathlib import Path

from config import STATE_DIR

from .tokens import valid_uid

MAX_ACCOUNTS = 512


def _file() -> Path:
    return Path(os.environ.get("NUXIVA_SOLAR_LINK_GRANTS") or STATE_DIR / "solar_link" / "grants.json")


def _load() -> dict:
    try:
        value = json.loads(_file().read_text(encoding="utf-8"))
    except FileNotFoundError:
        return {}
    if not isinstance(value, dict):
        raise ValueError("solar_link_registry_invalid")
    return value


def _save(value: dict) -> None:
    path = _file()
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_suffix(".tmp")
    temporary.write_text(json.dumps(value, indent=2), encoding="utf-8")
    temporary.chmod(0o600)
    temporary.replace(path)


def is_granted(uid: str) -> bool:
    return bool(_load().get(uid, {}).get("active"))


def listing() -> list[dict]:
    return [{"uid": uid, **item} for uid, item in sorted(_load().items())]


def pending() -> list[tuple[str, str]]:
    return [(uid, item["pending"]) for uid, item in _load().items() if item.get("pending")]


def mark(uid: str, active: bool, pending_kind: str | None) -> None:
    if not valid_uid(uid):
        raise ValueError("solar_link_invalid_user")
    data = _load()
    if uid not in data and len(data) >= MAX_ACCOUNTS:
        raise ValueError("solar_link_registry_full")
    data[uid] = {"name": uid, "active": active, "pending": pending_kind}
    _save(data)


def synced(uid: str) -> None:
    data = _load()
    if uid in data:
        data[uid]["pending"] = None
        _save(data)
