import asyncio
import ipaddress
import socket
from dataclasses import dataclass
from urllib.parse import urlsplit, urlunsplit

MAX_URL = 2048


class MediaError(RuntimeError):
    def __init__(self, code: str) -> None:
        super().__init__(code)
        self.code = code


@dataclass(frozen=True, slots=True)
class Target:
    url: str
    host: str
    address: str
    path: str

    @property
    def pinned(self) -> str:
        literal = f"[{self.address}]" if ":" in self.address else self.address
        return f"https://{literal}{self.path}"


def public(address: str) -> bool:
    try:
        ip = ipaddress.ip_address(address.split("%")[0])
    except ValueError:
        return False
    if isinstance(ip, ipaddress.IPv6Address) and ip.ipv4_mapped:
        ip = ip.ipv4_mapped
    return ip.is_global and not (ip.is_multicast or ip.is_reserved or ip.is_loopback or ip.is_link_local)


def parse(raw: str) -> tuple[str, str, str]:
    text = raw.strip() if isinstance(raw, str) else ""
    if not text or len(text) > MAX_URL or any(ord(c) < 33 or ord(c) == 127 for c in text):
        raise MediaError("blocked_url")
    parts = urlsplit(text)
    if parts.scheme != "https" or not parts.hostname or parts.username or parts.password:
        raise MediaError("blocked_url")
    try:
        port = parts.port
    except ValueError:
        raise MediaError("blocked_url")
    if port not in (None, 443):
        raise MediaError("blocked_url")
    host = parts.hostname.rstrip(".").lower()
    try:
        host = host.encode("idna").decode("ascii")
    except UnicodeError:
        raise MediaError("blocked_url")
    path = urlunsplit(("", "", parts.path or "/", parts.query, ""))
    return urlunsplit(("https", host, parts.path or "/", parts.query, "")), host, path


def _resolve(host: str) -> list[str]:
    try:
        return sorted({info[4][0] for info in socket.getaddrinfo(host, 443, type=socket.SOCK_STREAM)})
    except OSError:
        raise MediaError("unreachable")


async def target(raw: str, resolver=None) -> Target:
    url, host, path = parse(raw)
    try:
        ipaddress.ip_address(host)
        addresses = [host]
    except ValueError:
        addresses = await asyncio.to_thread(resolver or _resolve, host)
    if not addresses or not all(public(a) for a in addresses):
        raise MediaError("blocked_url")
    return Target(url, host, addresses[0], path)
