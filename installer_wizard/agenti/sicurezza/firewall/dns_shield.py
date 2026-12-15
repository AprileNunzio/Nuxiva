import asyncio
import hashlib
import ipaddress
import json
import os
import re
import socket
import struct
from pathlib import Path
from urllib.parse import urlsplit

import httpx

from config import ETC_DIR, STATE_DIR

CONFIG_FILE = ETC_DIR / "dns.json"
STATE = STATE_DIR.parent / "nuxiva-dns"
LISTS = STATE / "lists"
UNIT = "nuxiva-dns"
RESOLVED_DROPIN = Path("/etc/systemd/resolved.conf.d/nuxiva-dns.conf")
BIN = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-dns"
MAX_LIST = 64 * 1024 * 1024
MAX_ITEMS = 500
CATEGORIES = ("ads", "trackers", "malware", "phishing", "custom")
MODES = ("nxdomain", "sinkhole", "refused")
DOMAIN = re.compile(r"^(?=.{4,253}$)([a-z0-9_]([a-z0-9_-]{0,61}[a-z0-9_])?\.)+[a-z]{2,63}$")
LIST_ID = re.compile(r"^[a-z0-9-]{3,40}$")
PRESETS = {
    "ads-unified": {
        "title": "Pubblicità, tracker e siti pericolosi (elenco unificato)",
        "url": "https://raw.githubusercontent.com/StevenBlack/hosts/master/hosts",
        "category": "ads",
    },
    "phishing-certpl": {
        "title": "Siti di phishing e truffe (CERT Polska, aggiornato ogni giorno)",
        "url": "https://hole.cert.pl/domains/v2/domains_hosts.txt",
        "category": "phishing",
    },
}
DEFAULTS = {
    "enabled": True,
    "listen": "0.0.0.0:53",
    "upstreams": ["1.1.1.1:53", "9.9.9.9:53"],
    "mode": "nxdomain",
    "lists": [],
    "allow": [],
    "deny": [],
    "clients": [],
    "rate_per_sec": 100,
    "cache_entries": 8192,
    "rebinding_protection": True,
    "cname_inspection": True,
    "log_queries": True,
    "state_dir": str(STATE),
}


class DnsError(ValueError):
    pass


def read_config() -> dict:
    try:
        data = json.loads(CONFIG_FILE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        data = {}
    return {**DEFAULTS, **(data if isinstance(data, dict) else {})}


def write_config(data: dict) -> None:
    ETC_DIR.mkdir(parents=True, exist_ok=True)
    temporary = CONFIG_FILE.with_suffix(".tmp")
    temporary.write_text(json.dumps(data, indent=2, ensure_ascii=False), encoding="utf-8")
    os.chmod(temporary, 0o644)
    os.replace(temporary, CONFIG_FILE)


def domains(value, label: str) -> list[str]:
    if not isinstance(value, list) or len(value) > MAX_ITEMS:
        raise DnsError(f"{label}: elenco non valido (massimo {MAX_ITEMS})")
    out = []
    for item in value:
        text = str(item).strip().lower().rstrip(".")
        if not DOMAIN.match(text):
            raise DnsError(f"{label}: dominio non valido: {str(item)[:60]}")
        if text not in out:
            out.append(text)
    return out


def split_server(text: str) -> tuple[str, str]:
    text = text.strip()
    if text.startswith("["):
        host, _, rest = text[1:].partition("]")
        return host, rest.lstrip(":") or "53"
    if text.count(":") == 1:
        host, _, port = text.partition(":")
        return host, port or "53"
    return text, "53"


def upstreams(value) -> list[str]:
    if not isinstance(value, list) or not 1 <= len(value) <= 6:
        raise DnsError("server DNS: servono da 1 a 6 indirizzi")
    out = []
    for item in value:
        host, port = split_server(str(item))
        try:
            address = ipaddress.ip_address(host)
            number = int(port)
        except ValueError:
            raise DnsError(f"server DNS non valido: {str(item)[:60]}") from None
        if not 1 <= number <= 65535:
            raise DnsError(f"porta non valida: {number}")
        out.append(f"[{address}]:{number}" if address.version == 6 else f"{address}:{number}")
    return out


def networks(value) -> list[str]:
    if not isinstance(value, list) or len(value) > 64:
        raise DnsError("reti: elenco non valido")
    out = []
    for item in value:
        try:
            out.append(str(ipaddress.ip_network(str(item).strip(), strict=False)))
        except ValueError:
            raise DnsError(f"rete non valida: {str(item)[:60]}") from None
    return out


def number(value, low: int, high: int, label: str) -> int:
    try:
        parsed = int(value)
    except (TypeError, ValueError):
        raise DnsError(f"{label}: numero non valido") from None
    if not low <= parsed <= high:
        raise DnsError(f"{label}: valori ammessi da {low} a {high}")
    return parsed


def update_config(change: dict) -> dict:
    if not isinstance(change, dict):
        raise DnsError("richiesta non valida")
    data = read_config()
    for key in ("enabled", "rebinding_protection", "cname_inspection", "log_queries"):
        if key in change:
            data[key] = bool(change[key])
    if "mode" in change:
        if change["mode"] not in MODES:
            raise DnsError("modalità di blocco non valida")
        data["mode"] = change["mode"]
    if "upstreams" in change:
        data["upstreams"] = upstreams(change["upstreams"])
    if "allow" in change:
        data["allow"] = domains(change["allow"], "sempre consentiti")
    if "deny" in change:
        data["deny"] = domains(change["deny"], "sempre bloccati")
    if "clients" in change:
        data["clients"] = networks(change["clients"])
    if "rate_per_sec" in change:
        data["rate_per_sec"] = number(change["rate_per_sec"], 5, 2000, "richieste al secondo")
    if "cache_entries" in change:
        data["cache_entries"] = number(change["cache_entries"], 256, 65536, "dimensione della cache")
    write_config(data)
    return data


def check_url(url: str) -> str:
    parts = urlsplit(url)
    host = parts.hostname or ""
    if parts.scheme != "https" or not host or parts.username or parts.password or len(url) > 300:
        raise DnsError("serve un indirizzo https valido")
    try:
        ipaddress.ip_address(host)
    except ValueError:
        pass
    else:
        raise DnsError("l'indirizzo deve usare un nome, non un numero IP")
    try:
        found = {item[4][0] for item in socket.getaddrinfo(host, parts.port or 443, type=socket.SOCK_STREAM)}
    except OSError:
        raise DnsError("indirizzo non raggiungibile") from None
    for address in found:
        parsed = ipaddress.ip_address(address.split("%")[0])
        if parsed.is_private or parsed.is_loopback or parsed.is_link_local or parsed.is_multicast or parsed.is_reserved:
            raise DnsError("l'indirizzo punta a una rete privata")
    return url


async def fetch(url: str) -> bytes:
    body = bytearray()
    async with httpx.AsyncClient(follow_redirects=False, timeout=httpx.Timeout(30.0, connect=10.0)) as client:
        async with client.stream("GET", url, headers={"Accept": "text/plain"}) as response:
            if response.status_code != 200:
                raise DnsError(f"download non riuscito (errore {response.status_code})")
            async for chunk in response.aiter_bytes():
                body.extend(chunk)
                if len(body) > MAX_LIST:
                    raise DnsError("l'elenco supera 64 MB")
    return bytes(body)


def count_entries(text: str) -> int:
    total = 0
    for line in text.splitlines():
        line = line.split("#", 1)[0].strip()
        if line and not line.startswith(("!", "[", "@")):
            total += 1
    return total


async def add_list(preset: str = "", url: str = "", category: str = "custom") -> dict:
    if preset:
        if preset not in PRESETS:
            raise DnsError("elenco predefinito sconosciuto")
        url, category, identifier = PRESETS[preset]["url"], PRESETS[preset]["category"], preset
    else:
        if category not in CATEGORIES:
            raise DnsError("categoria non valida")
        identifier = "custom-" + hashlib.sha256(url.encode()).hexdigest()[:10]
    await asyncio.to_thread(check_url, url)
    raw = await fetch(url)
    text = raw.decode("utf-8", "replace")
    entries = count_entries(text)
    if entries == 0:
        raise DnsError("l'elenco scaricato è vuoto")
    LISTS.mkdir(parents=True, exist_ok=True)
    target = LISTS / f"{identifier}.txt"
    temporary = target.with_suffix(".tmp")
    temporary.write_text(text, encoding="utf-8")
    os.chmod(temporary, 0o644)
    os.replace(temporary, target)
    data = read_config()
    kept = [item for item in data["lists"] if item.get("id") != identifier]
    kept.append({"id": identifier, "path": str(target), "category": category, "url": url, "entries": entries})
    data["lists"] = kept
    write_config(data)
    return kept[-1]


def remove_list(identifier: str) -> None:
    if not LIST_ID.match(identifier):
        raise DnsError("elenco non valido")
    data = read_config()
    if not any(item.get("id") == identifier for item in data["lists"]):
        raise DnsError("elenco non trovato")
    data["lists"] = [item for item in data["lists"] if item.get("id") != identifier]
    write_config(data)
    (LISTS / f"{identifier}.txt").unlink(missing_ok=True)


def read_stats() -> dict:
    try:
        data = json.loads((STATE / "stats.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return data if isinstance(data, dict) else {}


async def systemctl(*args: str) -> tuple[int, str]:
    process = await asyncio.create_subprocess_exec("systemctl", *args, stdout=asyncio.subprocess.PIPE,
                                                   stderr=asyncio.subprocess.STDOUT)
    try:
        out, _ = await asyncio.wait_for(process.communicate(), 30)
    except asyncio.TimeoutError:
        process.kill()
        return 124, "tempo scaduto"
    return process.returncode or 0, out.decode("utf-8", "replace").strip()


async def status() -> dict:
    installed = BIN.exists()
    running = False
    if installed:
        code, _ = await systemctl("is-active", "--quiet", UNIT)
        running = code == 0
    data = read_config()
    return {
        "installed": installed,
        "running": running,
        "config": data,
        "stats": read_stats(),
        "presets": [{"id": key, **value} for key, value in PRESETS.items()],
        "address": primary_address(),
    }


def primary_address() -> str:
    try:
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as probe:
            probe.connect(("192.0.2.1", 9))
            return probe.getsockname()[0]
    except OSError:
        return ""


async def release_stub(release: bool) -> None:
    if not Path("/run/systemd/resolve").is_dir():
        return
    if release:
        RESOLVED_DROPIN.parent.mkdir(parents=True, exist_ok=True)
        RESOLVED_DROPIN.write_text("[Resolve]\nDNSStubListener=no\n", encoding="utf-8")
        os.chmod(RESOLVED_DROPIN, 0o644)
    elif RESOLVED_DROPIN.exists():
        RESOLVED_DROPIN.unlink()
    else:
        return
    await systemctl("restart", "systemd-resolved")


async def set_service(run: bool) -> None:
    if not BIN.exists():
        raise DnsError("il motore DNS non è ancora installato")
    if run:
        await release_stub(True)
    code, out = await systemctl("enable" if run else "disable", "--now", UNIT)
    if code != 0:
        if run:
            await release_stub(False)
        raise DnsError(f"servizio non modificato: {out[-200:]}")
    if not run:
        await release_stub(False)


def question(name: str, ident: int) -> bytes:
    labels = b"".join(bytes([len(label)]) + label.encode() for label in name.split("."))
    return struct.pack(">HHHHHH", ident, 0x0100, 1, 0, 0, 0) + labels + b"\0" + struct.pack(">HH", 1, 1)


def skip_name(packet: bytes, at: int) -> int:
    while at < len(packet):
        length = packet[at]
        if length & 0xC0 == 0xC0:
            return at + 2
        if length == 0:
            return at + 1
        at += length + 1
    return len(packet)


def lookup_sync(name: str, port: int) -> dict:
    ident = int.from_bytes(os.urandom(2), "big")
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.settimeout(4)
        sock.sendto(question(name, ident), ("127.0.0.1", port))
        reply, _ = sock.recvfrom(4096)
    if len(reply) < 12 or int.from_bytes(reply[:2], "big") != ident:
        raise DnsError("risposta non valida")
    rcode = reply[3] & 0xF
    at = skip_name(reply, 12) + 4
    addresses = []
    for _ in range(int.from_bytes(reply[6:8], "big")):
        at = skip_name(reply, at)
        rtype, _, _, size = struct.unpack(">HHIH", reply[at:at + 10])
        at += 10
        if rtype == 1 and size == 4:
            addresses.append(socket.inet_ntoa(reply[at:at + 4]))
        at += size
    blocked = rcode in (3, 5) or addresses == ["0.0.0.0"]
    return {"name": name, "rcode": rcode, "addresses": addresses, "blocked": blocked}


async def lookup(name: str) -> dict:
    name = str(name).strip().lower().rstrip(".")
    if not DOMAIN.match(name):
        raise DnsError("dominio non valido")
    port = int(str(read_config()["listen"]).rpartition(":")[2] or 53)
    try:
        return await asyncio.to_thread(lookup_sync, name, port)
    except (OSError, struct.error, IndexError):
        raise DnsError("il filtro DNS non risponde") from None
