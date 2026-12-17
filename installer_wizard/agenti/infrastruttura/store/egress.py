from __future__ import annotations

import json
import os
import re
import tempfile
from pathlib import Path
from typing import Any

from agenti.store.netguard import Resolver, UnsafeUrl, is_public_address, resolve_public_https

HOST_RE = re.compile(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$")
MAX_HOSTS = 16
MAX_OWNERS = 512


def clean_hosts(values: Any) -> list[str]:
    hosts: list[str] = []
    for value in list(values or [])[:MAX_HOSTS]:
        host = str(value).strip().lower().rstrip(".")
        if re.fullmatch(r"[0-9.]+", host) or ":" in host or not HOST_RE.match(host):
            continue
        if host not in hosts:
            hosts.append(host)
    return hosts


def approvals_file() -> Path:
    from config import STATE_DIR
    return Path(os.environ.get("NUXIVA_EGRESS_FILE", str(STATE_DIR / "egress_approvals.json")))


def _load() -> dict[str, list[str]]:
    path = approvals_file()
    if not path.is_file():
        return {}
    try:
        raw = json.loads(path.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    owners = raw.get("owners") if isinstance(raw, dict) else None
    if not isinstance(owners, dict):
        return {}
    return {str(k): clean_hosts(v) for k, v in owners.items() if isinstance(v, list)}


def _save(owners: dict[str, list[str]]) -> None:
    path = approvals_file()
    path.parent.mkdir(parents=True, exist_ok=True)
    fd, tmp = tempfile.mkstemp(prefix=".egress_", dir=str(path.parent))
    try:
        with os.fdopen(fd, "w", encoding="utf-8") as handle:
            json.dump({"owners": owners}, handle, indent=2)
        os.chmod(tmp, 0o600)
        os.replace(tmp, path)
    except Exception:
        Path(tmp).unlink(missing_ok=True)
        raise


_DECLARED: dict[str, list[str]] = {}


def register_declared(owner: str, hosts: list[str]) -> None:
    cleaned = clean_hosts(hosts)
    if cleaned and (owner in _DECLARED or len(_DECLARED) < MAX_OWNERS):
        _DECLARED[owner] = cleaned


def declared_owners() -> dict[str, dict[str, list[str]]]:
    return {owner: {"declared": hosts, "approved": approved_hosts(owner, hosts)} for owner, hosts in sorted(_DECLARED.items())}


def approved_hosts(owner: str, declared: list[str]) -> list[str]:
    allowed = set(declared)
    return [h for h in _load().get(owner, []) if h in allowed]


def set_approved(owner: str, declared: list[str], hosts: Any) -> list[str]:
    requested = clean_hosts(hosts)
    unknown = [h for h in requested if h not in declared]
    if unknown:
        raise ValueError(f"host_not_declared:{unknown[0]}")
    owners = _load()
    if requested:
        if owner not in owners and len(owners) >= MAX_OWNERS:
            raise ValueError("too_many_owners")
        owners[owner] = requested
    else:
        owners.pop(owner, None)
    _save(owners)
    return requested


def resolve_allowed(owner: str, declared: list[str], resolver: Resolver | None = None) -> dict[str, list[str]]:
    resolved: dict[str, list[str]] = {}
    for host in approved_hosts(owner, declared):
        try:
            _, addresses = resolve_public_https(f"https://{host}/", resolver)
        except UnsafeUrl:
            continue
        public = [a for a in addresses if is_public_address(a)]
        if public:
            resolved[host] = public
    return resolved
