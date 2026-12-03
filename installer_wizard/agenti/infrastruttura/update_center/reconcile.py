from __future__ import annotations

import json
import re
import time
from pathlib import Path
from typing import Any, Dict, Optional

from . import native

MAX_FAILURES = 5
STABLE_SECONDS = 600.0
BASE_BACKOFF = 300.0
MAX_BACKOFF = 21600.0
_VERSION = re.compile(r"^v?(\d{1,9})(?:\.(\d{1,9})){0,3}$")


def _rust() -> bool:
    return native.RUST and hasattr(native._native, "update_reconcile")


def _key(value: Any) -> Optional[tuple]:
    if not isinstance(value, str):
        return None
    text = value.strip()
    if not text or len(text) > 40 or not _VERSION.fullmatch(text):
        return None
    parts = [int(piece) for piece in text.removeprefix("v").split(".")]
    return tuple(parts + [0] * (4 - len(parts)))


def _number(value: Any) -> Optional[float]:
    if isinstance(value, bool) or not isinstance(value, (int, float)):
        return None
    number = float(value)
    return number if number == number and abs(number) != float("inf") and number > 0 else None


def backoff(failures: int) -> float:
    return min(BASE_BACKOFF * 3 ** min(max(failures - 1, 0), 8), MAX_BACKOFF)


def _hold(reason: str, retry_in: Optional[float] = None) -> Dict[str, Any]:
    return {"action": "hold", "reason": reason, "target": None, "retry_in": retry_in}


def _py_plan(data: Dict[str, Any]) -> Dict[str, Any]:
    mesh_text = data.get("mesh")
    if not isinstance(mesh_text, str):
        return _hold("mesh_unknown")
    current, mesh = _key(data.get("current")), _key(mesh_text)
    if current is None or mesh is None:
        return _hold("version_invalid")
    if current == mesh:
        return {"action": "none", "reason": "aligned", "target": None, "retry_in": None}
    if current > mesh:
        return _hold("ahead_of_mesh")
    if data.get("busy") is True:
        return _hold("busy", BASE_BACKOFF)
    if data.get("verified") is not True:
        return _hold("unverified", BASE_BACKOFF)
    failures = data.get("failures") if isinstance(data.get("failures"), int) and not isinstance(data.get("failures"), bool) else 0
    if failures >= MAX_FAILURES:
        return _hold("blocked_after_failures")
    now = _number(data.get("now")) or 0.0
    since = _number(data.get("mesh_since"))
    if since is not None and now - since < STABLE_SECONDS:
        return _hold("mesh_not_stable", STABLE_SECONDS - max(now - since, 0.0))
    last = _number(data.get("last_attempt"))
    if failures > 0 and last is not None:
        wait = backoff(failures)
        if now - last < wait:
            return _hold("backoff", wait - max(now - last, 0.0))
    return {"action": "align", "reason": "behind_mesh", "target": mesh_text.strip().lstrip("v"), "retry_in": None}


def plan(data: Dict[str, Any]) -> Dict[str, Any]:
    if _rust():
        try:
            return json.loads(native._native.update_reconcile(json.dumps(data)))
        except ValueError:
            return _hold("version_invalid")
    return _py_plan(data)


def mesh_version(state_file: Path, current: str, now: Optional[float] = None) -> Dict[str, Any]:
    stamp = time.time() if now is None else now
    try:
        saved = json.loads(state_file.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        saved = {}
    if not isinstance(saved, dict) or saved.get("version") != current:
        saved = {"version": current, "since": stamp}
        try:
            state_file.parent.mkdir(parents=True, exist_ok=True)
            state_file.write_text(json.dumps(saved), encoding="utf-8")
        except OSError:
            pass
    since = _number(saved.get("since")) or stamp
    return {"version": current, "since": since}


def for_node(node: Dict[str, Any], mesh: Dict[str, Any], now: float) -> Dict[str, Any]:
    update = node.get("update") or {}
    track = node.get("reconcile") or {}
    busy = update.get("state") in ("checking", "downloading", "installing", "awaiting_user")
    result = plan({"current": node.get("version"), "mesh": mesh.get("version"), "mesh_since": mesh.get("since"),
                   "verified": True, "busy": busy, "failures": int(track.get("failures") or 0),
                   "last_attempt": track.get("last_attempt"), "now": now})
    return {**result, "mesh": mesh.get("version")}


def track(node: Dict[str, Any], mesh_version_text: Optional[str], now: float) -> None:
    update = node.get("update") or {}
    current = {"failures": 0, "last_attempt": None, **(node.get("reconcile") or {})}
    reported = node.get("version")
    if reported and reported == mesh_version_text:
        current = {"failures": 0, "last_attempt": None}
    elif update.get("state") in ("failed", "rolled_back"):
        error_at = (update.get("last_error") or {}).get("at")
        if error_at and error_at != current.get("last_error_at"):
            current = {"failures": min(int(current.get("failures") or 0) + 1, MAX_FAILURES),
                       "last_attempt": error_at, "last_error_at": error_at}
    node["reconcile"] = current
