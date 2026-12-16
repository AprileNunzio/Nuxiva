from __future__ import annotations

import ipaddress
import re
import socket
from typing import Callable
from urllib.parse import urlsplit

ALLOWED_PORTS = frozenset({443, 8443})
BLOCKED_SUFFIXES = (".local", ".localhost", ".internal", ".lan", ".home", ".corp", ".intranet", ".localdomain")
BLOCKED_NAMES = frozenset({"localhost", "metadata", "metadata.google.internal", "instance-data"})
HOST_RE = re.compile(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)*$")
MAX_URL_LENGTH = 2048

Resolver = Callable[[str, int], list[str]]


class UnsafeUrl(ValueError):
    pass


def _system_resolver(host: str, port: int) -> list[str]:
    try:
        rows = socket.getaddrinfo(host, port, type=socket.SOCK_STREAM)
    except socket.gaierror as exc:
        raise UnsafeUrl("host_unresolvable") from exc
    return sorted({row[4][0] for row in rows})


def is_public_address(value: str) -> bool:
    try:
        ip = ipaddress.ip_address(value.split("%", 1)[0])
    except ValueError:
        return False
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped is not None:
        ip = ip.ipv4_mapped
    if isinstance(ip, ipaddress.IPv6Address) and (ip.sixtofour is not None or ip.teredo is not None):
        return False
    return ip.is_global and not ip.is_multicast


def resolve_public_https(url: str, resolver: Resolver | None = None) -> tuple[str, list[str]]:
    cleaned = str(url or "").strip()
    if not cleaned or len(cleaned) > MAX_URL_LENGTH or any(ord(c) < 33 or ord(c) == 127 for c in cleaned):
        raise UnsafeUrl("invalid_url")
    parts = urlsplit(cleaned)
    if parts.scheme != "https":
        raise UnsafeUrl("https_required")
    if parts.username is not None or parts.password is not None or "@" in parts.netloc:
        raise UnsafeUrl("credentials_in_url_not_allowed")
    if parts.fragment:
        raise UnsafeUrl("fragment_not_allowed")
    host = (parts.hostname or "").lower().rstrip(".")
    try:
        port = parts.port or 443
    except ValueError as exc:
        raise UnsafeUrl("invalid_port") from exc
    if port not in ALLOWED_PORTS:
        raise UnsafeUrl("port_not_allowed")
    if not host:
        raise UnsafeUrl("host_missing")
    try:
        literal = ipaddress.ip_address(host)
    except ValueError:
        literal = None
    if literal is not None:
        if not is_public_address(host):
            raise UnsafeUrl("address_not_public")
        return cleaned, [str(literal)]
    if host in BLOCKED_NAMES or host.endswith(BLOCKED_SUFFIXES) or "." not in host or not HOST_RE.match(host):
        raise UnsafeUrl("host_not_allowed")
    addresses = (resolver or _system_resolver)(host, port)
    if not addresses:
        raise UnsafeUrl("host_unresolvable")
    if not all(is_public_address(a) for a in addresses):
        raise UnsafeUrl("address_not_public")
    return cleaned, list(addresses)


def validate_public_https_url(url: str, resolver: Resolver | None = None) -> str:
    return resolve_public_https(url, resolver)[0]
