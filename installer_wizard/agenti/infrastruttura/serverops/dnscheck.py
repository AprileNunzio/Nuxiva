import asyncio
import ipaddress
import re
import secrets
import socket
import struct

from agenti.serverops.verify import _check, _summary

TYPES = {"A": 1, "NS": 2, "CNAME": 5, "MX": 15, "TXT": 16, "AAAA": 28, "CAA": 257}
NAMES = {value: key for key, value in TYPES.items()}
DEFAULT_RESOLVERS = ("1.1.1.1", "8.8.8.8", "9.9.9.9")
TIMEOUT = 4
PORT = 53
MAX_RESOLVERS = 6
MAX_POINTERS = 16
LABEL = re.compile(r"^[A-Za-z0-9_]([A-Za-z0-9_-]{0,61}[A-Za-z0-9_])?$")


class DnsError(ValueError):
    pass


def _name(domain: str) -> str:
    text = str(domain or "").strip().rstrip(".").lower()
    labels = text.split(".")
    if not 1 < len(labels) or len(text) > 253 or not all(LABEL.fullmatch(label) for label in labels):
        raise DnsError("remote.invalid.host")
    return text


def _resolver(address: str) -> str:
    try:
        ip = ipaddress.ip_address(str(address).strip())
    except ValueError as exc:
        raise DnsError("remote.invalid.host") from exc
    if ip.is_unspecified or ip.is_multicast or ip.is_link_local or ip.is_reserved:
        raise DnsError("remote.invalid.host")
    return str(ip)


def _encode(name: str, rtype: int, ident: int) -> bytes:
    body = b"".join(bytes([len(label)]) + label.encode("ascii") for label in name.split(".")) + b"\x00"
    return struct.pack("!HHHHHH", ident, 0x0100, 1, 0, 0, 0) + body + struct.pack("!HH", rtype, 1)


def _read_name(data: bytes, offset: int) -> tuple[str, int]:
    labels, end, jumps = [], -1, 0
    while True:
        if offset >= len(data):
            raise DnsError("remote.dns.malformed")
        size = data[offset]
        if size & 0xC0 == 0xC0:
            if offset + 1 >= len(data):
                raise DnsError("remote.dns.malformed")
            if end < 0:
                end = offset + 2
            jumps += 1
            if jumps > MAX_POINTERS:
                raise DnsError("remote.dns.malformed")
            offset = ((size & 0x3F) << 8) | data[offset + 1]
            continue
        if size & 0xC0:
            raise DnsError("remote.dns.malformed")
        offset += 1
        if size == 0:
            return ".".join(labels), end if end >= 0 else offset
        if offset + size > len(data):
            raise DnsError("remote.dns.malformed")
        labels.append(data[offset:offset + size].decode("ascii", "replace"))
        offset += size


def _value(rtype: int, data: bytes, start: int, length: int) -> str:
    raw = data[start:start + length]
    if rtype == 1 and length == 4:
        return str(ipaddress.IPv4Address(raw))
    if rtype == 28 and length == 16:
        return str(ipaddress.IPv6Address(raw))
    if rtype in (2, 5):
        return _read_name(data, start)[0]
    if rtype == 15 and length > 2:
        return f"{struct.unpack('!H', raw[:2])[0]} {_read_name(data, start + 2)[0]}"
    if rtype == 16:
        parts, index = [], 0
        while index < len(raw):
            size = raw[index]
            parts.append(raw[index + 1:index + 1 + size].decode("utf-8", "replace"))
            index += 1 + size
        return "".join(parts)
    if rtype == 257 and length > 2:
        tag_len = raw[1]
        return f"{raw[0]} {raw[2:2 + tag_len].decode('ascii', 'replace')} {raw[2 + tag_len:].decode('utf-8', 'replace')}"
    return raw.hex()


def _decode(data: bytes, ident: int, question: str, rtype: int) -> dict:
    if len(data) < 12:
        raise DnsError("remote.dns.malformed")
    got, flags, qd, an = struct.unpack("!HHHH", data[:8])
    if got != ident or not flags & 0x8000 or qd != 1:
        raise DnsError("remote.dns.malformed")
    offset = 12
    asked, offset = _read_name(data, offset)
    if asked.lower() != question or struct.unpack("!HH", data[offset:offset + 4])[0] != rtype:
        raise DnsError("remote.dns.malformed")
    offset += 4
    answers = []
    for _ in range(min(an, 64)):
        _, offset = _read_name(data, offset)
        if offset + 10 > len(data):
            raise DnsError("remote.dns.malformed")
        kind, _, ttl, length = struct.unpack("!HHIH", data[offset:offset + 10])
        offset += 10
        if offset + length > len(data):
            raise DnsError("remote.dns.malformed")
        if kind in NAMES:
            answers.append({"type": NAMES[kind], "value": _value(kind, data, offset, length), "ttl": ttl})
        offset += length
    return {"rcode": flags & 0x0F, "truncated": bool(flags & 0x0200), "answers": answers}


def _exchange(resolver: str, packet: bytes, tcp: bool) -> bytes:
    family = socket.AF_INET6 if ":" in resolver else socket.AF_INET
    with socket.socket(family, socket.SOCK_STREAM if tcp else socket.SOCK_DGRAM) as sock:
        sock.settimeout(TIMEOUT)
        if tcp:
            sock.connect((resolver, PORT))
            sock.sendall(struct.pack("!H", len(packet)) + packet)
            size = struct.unpack("!H", sock.recv(2))[0]
            data = b""
            while len(data) < size:
                chunk = sock.recv(size - len(data))
                if not chunk:
                    break
                data += chunk
            return data
        sock.connect((resolver, PORT))
        sock.send(packet)
        return sock.recv(4096)


def query(domain: str, record: str, resolver: str, port: int = 53) -> dict:
    name, rtype, target = _name(domain), TYPES.get(record.upper()), _resolver(resolver)
    if rtype is None:
        raise DnsError("remote.dns.type")
    ident = secrets.randbelow(65536)
    packet = _encode(name, rtype, ident)
    result = _decode(_exchange(target, packet, False), ident, name, rtype)
    if result["truncated"]:
        result = _decode(_exchange(target, packet, True), ident, name, rtype)
    return result


def _norm(value: str) -> str:
    return str(value).strip().rstrip(".").lower()


def _lookup(domain: str, record: str, resolver: str) -> dict:
    try:
        return {"ok": True, **query(domain, record, resolver)}
    except DnsError as exc:
        return {"ok": False, "reason": str(exc)}
    except (OSError, struct.error, IndexError, UnicodeError) as exc:
        return {"ok": False, "reason": type(exc).__name__}


def _evaluate(domain: str, expect: dict, resolvers: list[str]) -> list[dict]:
    checks, tallies = [], {}
    wanted = {record.upper(): {_norm(v) for v in values} for record, values in expect.items()} or {"A": None}
    for resolver in resolvers:
        for record, values in wanted.items():
            found = _lookup(domain, record, resolver)
            identifier = f"dns.{record.lower()}@{resolver}"
            if not found["ok"]:
                checks.append(_check(identifier, "not_run", reason=found["reason"]))
                tallies.setdefault(resolver, []).append("not_run")
                continue
            seen = {_norm(a["value"]) for a in found["answers"] if a["type"] == record}
            if values is None:
                status = "pass" if found["rcode"] == 0 and seen else "fail"
            else:
                status = "pass" if seen == values else "fail"
            checks.append(_check(identifier, status, rcode=found["rcode"], values=sorted(seen), expected=sorted(values or [])))
            tallies.setdefault(resolver, []).append(status)
    if len(resolvers) > 1:
        done = [all(t == "pass" for t in rows) for rows in tallies.values()]
        status = "pass" if all(done) else "warn" if any(done) else "fail"
        checks.append(_check("dns.propagation", status, agreeing=sum(done), resolvers=len(done)))
    caa = _lookup(domain, "CAA", resolvers[0])
    if caa["ok"]:
        checks.append(_check("dns.caa", "pass" if any(a["type"] == "CAA" for a in caa["answers"]) else "warn", records=[a["value"] for a in caa["answers"] if a["type"] == "CAA"]))
    else:
        checks.append(_check("dns.caa", "not_run", reason=caa["reason"]))
    return checks


async def check_dns(domain: str, expect: dict | None = None, resolvers: list[str] | None = None) -> dict:
    name = _name(domain)
    chosen = [_resolver(r) for r in (resolvers or DEFAULT_RESOLVERS)][:MAX_RESOLVERS]
    if not isinstance(expect or {}, dict) or any(str(k).upper() not in TYPES or not isinstance(v, (list, tuple)) for k, v in (expect or {}).items()):
        raise DnsError("remote.dns.type")
    checks = await asyncio.to_thread(_evaluate, name, expect or {}, chosen)
    summary = _summary(name, checks)
    summary["domain"] = summary.pop("url")
    return summary


__all__ = ["check_dns", "query", "DnsError"]
