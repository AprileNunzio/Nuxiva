import hashlib
import hmac
import json
import re
import secrets
import time

CONTEXT = b"nuxiva-solar-link-v1"
AUDIENCE = "solar"
KINDS = frozenset({"enter", "grant", "revoke", "audit", "metrics", "backup", "restore", "verify"})
UID_RE = re.compile(r"[A-Za-z0-9_.@-]{1,64}")
MAX_TTL_MS = 120_000


def valid_uid(uid: str) -> bool:
    return isinstance(uid, str) and UID_RE.fullmatch(uid) is not None


def sign(key: bytes, kind: str, uid: str, name: str, ttl_ms: int = 60_000, now_ms: int | None = None, nonce: str | None = None) -> str:
    if kind not in KINDS or not valid_uid(uid) or not 0 < len(name) <= 64 or len(key) != 32:
        raise ValueError("solar_link_invalid_claims")
    if not 0 < ttl_ms <= MAX_TTL_MS:
        raise ValueError("solar_link_invalid_ttl")
    now = int(time.time() * 1000) if now_ms is None else now_ms
    claims = {"aud": AUDIENCE, "exp": now + ttl_ms, "n": nonce or secrets.token_hex(16), "k": kind, "uid": uid, "name": name}
    payload = json.dumps(claims, separators=(",", ":"), sort_keys=True).encode()
    tag = hmac.new(key, CONTEXT + payload, hashlib.sha256).digest()
    return f"v1.{payload.hex()}.{tag.hex()}"
