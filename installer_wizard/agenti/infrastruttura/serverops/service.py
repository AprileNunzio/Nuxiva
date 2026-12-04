import json

from agenti.serverops.keystore import Unavailable, keystore, now_ms

DEFAULT_TTL_MS = 3_600_000
DEFAULT_USES = 50
KINDS = ("password", "private_key", "token")


def _secret_bytes(secret: str) -> bytes:
    if not isinstance(secret, str):
        raise ValueError("remote.invalid.secret")
    return secret.encode("utf-8")


def store_credential(cred_id: str, kind: str, host: str, user: str, secret: str, ttl_ms: int = DEFAULT_TTL_MS, max_uses: int = DEFAULT_USES) -> None:
    keystore.call("store", cred_id, kind, host, user, _secret_bytes(secret), int(ttl_ms), int(max_uses), now_ms(), persist=True)


def lease(cred_id: str, host: str, user: str) -> bytes:
    secret = bytes(keystore.call("lease", cred_id, host, user, now_ms(), persist=True))
    return secret


def credentials() -> list[dict]:
    return json.loads(keystore.call("list", now_ms()))


def revoke(cred_id: str) -> None:
    keystore.call("revoke", cred_id, persist=True)


def revoke_all() -> int:
    return int(keystore.call("revoke_all", persist=True))


def erase(cred_id: str) -> None:
    keystore.call("erase", cred_id, persist=True)


def purge() -> int:
    return int(keystore.call("purge", now_ms(), persist=True))


def pin_host(host: str, port: int, fingerprint: str, replace: bool = False) -> None:
    keystore.call("pin_replace" if replace else "pin", host, int(port), fingerprint, persist=True)


def forget_host(host: str, port: int) -> None:
    keystore.call("pin_forget", host, int(port), persist=True)


def verify_host(host: str, port: int, fingerprint: str) -> str:
    return str(keystore.call("pin_verify", host, int(port), fingerprint))


def pinned_hosts() -> list[dict]:
    return [{"endpoint": endpoint, "fingerprints": prints} for endpoint, prints in json.loads(keystore.call("pin_list"))]


def redact(text: str, secrets: list[bytes] | None = None) -> str:
    return keystore.redact(text, secrets)


__all__ = ["Unavailable", "KINDS"]
