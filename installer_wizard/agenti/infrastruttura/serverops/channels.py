import asyncio
import re
import socket
import ssl

from agenti.serverops.verify import HOST

PORTS = (22, 80, 443, 5986, 8443)
TIMEOUT = 4
PREFERENCE = {"ssh": 3, "winrm": 3, "api": 2, "web": 1}
SSH_BANNER = re.compile(rb"^SSH-\d\.\d")


def _http(host: str, port: int, tls: bool) -> dict:
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    context.check_hostname = False
    context.verify_mode = ssl.CERT_NONE
    with socket.create_connection((host, port), timeout=TIMEOUT) as raw:
        stream = context.wrap_socket(raw, server_hostname=host) if tls else raw
        stream.settimeout(TIMEOUT)
        stream.sendall(f"GET / HTTP/1.0\r\nHost: {host}\r\nAccept: application/json, text/html\r\nUser-Agent: nuxiva-probe\r\n\r\n".encode())
        data = b""
        while len(data) < 4096:
            chunk = stream.recv(2048)
            if not chunk:
                break
            data += chunk
    head, _, body = data.partition(b"\r\n\r\n")
    lowered = head.lower()
    return {"json": b"application/json" in lowered, "html": b"text/html" in lowered or b"<html" in body[:512].lower(), "form": b"<form" in body.lower() or b"type=\"password\"" in body.lower()}


def _probe_port(host: str, port: int) -> dict:
    try:
        with socket.create_connection((host, port), timeout=TIMEOUT) as raw:
            if port == 22:
                raw.settimeout(TIMEOUT)
                banner = raw.recv(64)
                return {"port": port, "open": True, "ssh": bool(SSH_BANNER.match(banner))}
    except OSError:
        return {"port": port, "open": False}
    if port == 5986:
        return {"port": port, "open": True, "tls": True}
    try:
        return {"port": port, "open": True, **_http(host, port, port in (443, 8443))}
    except (OSError, ssl.SSLError):
        return {"port": port, "open": True, "http": False}


def score(findings: list[dict]) -> list[dict]:
    channels: dict[str, dict] = {}

    def add(identifier: str, points: int, evidence: str, port: int) -> None:
        row = channels.setdefault(identifier, {"id": identifier, "score": 0, "evidence": [], "port": port})
        row["score"] += points
        row["evidence"].append(evidence)

    for item in findings:
        if not item.get("open"):
            continue
        port = item["port"]
        if item.get("ssh"):
            add("ssh", 3, f"ssh_banner:{port}", port)
        if item.get("tls") and port == 5986:
            add("winrm", 2, f"tls_port:{port}", port)
        if item.get("json"):
            add("api", 3, f"json_response:{port}", port)
        if item.get("html"):
            add("web", 2, f"html_response:{port}", port)
        if item.get("form"):
            add("web", 1, f"login_form:{port}", port)
    return sorted(channels.values(), key=lambda r: (r["score"] + PREFERENCE[r["id"]], r["score"]), reverse=True)


async def probe(host: str) -> dict:
    if not HOST.fullmatch(host or ""):
        raise ValueError("remote.invalid.host")
    findings = await asyncio.gather(*(asyncio.to_thread(_probe_port, host, port) for port in PORTS))
    ranked = score(list(findings))
    return {"host": host, "open_ports": [f["port"] for f in findings if f["open"]], "channels": ranked, "recommended": ranked[0]["id"] if ranked else ""}
