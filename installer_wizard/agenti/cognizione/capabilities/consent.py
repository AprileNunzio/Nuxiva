import hashlib
import hmac
import json
import secrets
import threading
import time

TTL = 120.0
MAX_PENDING = 32
ID_PREFIX = "cs_"
_KEY = secrets.token_bytes(32)
_LOCK = threading.Lock()
_ITEMS: dict[str, dict] = {}


def digest(name: str, args: dict) -> str:
    body = json.dumps({"tool": name, "args": args}, sort_keys=True, separators=(",", ":"), ensure_ascii=False, default=str)
    return hmac.new(_KEY, body.encode("utf-8"), hashlib.sha256).hexdigest()


def _sweep(now: float) -> None:
    for key in [k for k, row in _ITEMS.items() if now - row["at"] > TTL]:
        del _ITEMS[key]


def request(token_id: str, label: str, name: str, args: dict, now: float | None = None) -> str:
    now = time.time() if now is None else now
    wanted = digest(name, args)
    with _LOCK:
        _sweep(now)
        for key, row in _ITEMS.items():
            if row["token"] == token_id and row["digest"] == wanted and row["state"] == "pending":
                return key
        if sum(1 for row in _ITEMS.values() if row["state"] == "pending") >= MAX_PENDING:
            raise OverflowError("consent.too_many")
        key = ID_PREFIX + secrets.token_urlsafe(24)
        _ITEMS[key] = {"token": token_id, "label": str(label)[:60], "tool": name, "args": _preview(args), "digest": wanted,
                       "state": "pending", "at": now, "by": ""}
        return key


def _preview(args: dict) -> dict:
    return {str(k)[:64]: str(v)[:200] for k, v in list(args.items())[:24]}


def pending(now: float | None = None) -> list[dict]:
    now = time.time() if now is None else now
    with _LOCK:
        _sweep(now)
        return [{"id": key, "label": row["label"], "tool": row["tool"], "args": row["args"], "at": row["at"],
                 "expires_in": max(0, round(TTL - (now - row["at"])))} for key, row in _ITEMS.items() if row["state"] == "pending"]


def decide(consent_id: str, approve: bool, user: str, now: float | None = None) -> bool:
    now = time.time() if now is None else now
    with _LOCK:
        _sweep(now)
        row = _ITEMS.get(consent_id)
        if row is None or row["state"] != "pending":
            return False
        row["state"], row["by"] = ("approved" if approve else "denied"), str(user)[:60]
        return True


def redeem(consent_id: object, token_id: str, name: str, args: dict, now: float | None = None) -> str:
    if not isinstance(consent_id, str) or not consent_id.startswith(ID_PREFIX) or len(consent_id) > 64:
        return "invalid"
    now = time.time() if now is None else now
    wanted = digest(name, args)
    with _LOCK:
        _sweep(now)
        row = _ITEMS.get(consent_id)
        if row is None:
            return "expired"
        if not hmac.compare_digest(row["token"], token_id) or not hmac.compare_digest(row["digest"], wanted):
            return "mismatch"
        if row["state"] == "pending":
            return "pending"
        del _ITEMS[consent_id]
        return row["state"]


def clear() -> None:
    with _LOCK:
        _ITEMS.clear()
