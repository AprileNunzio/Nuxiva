import asyncio
import hashlib
import json
import logging
import os
import socket
import struct
import subprocess
import time
from collections import OrderedDict
from collections.abc import Awaitable, Callable
from pathlib import Path

from config import STATE_DIR

log = logging.getLogger("nuxiva.content")

BIN = Path(os.environ.get("NUXIVA_NATIVE_HOME", "/opt/nuxiva-native")) / "bin" / "nuxiva-scan"
CLAMD_SOCKETS = ("/run/clamav/clamd.ctl", "/var/run/clamav/clamd.ctl")
QUARANTINE = STATE_DIR / "quarantine"
LIMIT = 32 * 1024 * 1024
BUDGET = 128 * 1024 * 1024
KEEP_ITEMS = 50
KEEP_BYTES = 256 * 1024 * 1024
UNSAFE = frozenset({"POST", "PUT", "PATCH"})
TYPES = ("multipart/form-data", "application/octet-stream", "application/zip", "application/x-zip", "application/pdf",
         "application/msword", "application/vnd.", "application/x-msdownload", "application/x-dosexec",
         "application/java-archive", "application/x-sh", "application/x-executable")
STATS = {"scanned": 0, "blocked": 0, "suspicious": 0, "oversize": 0, "errors": 0}
SEEN: "OrderedDict[str, dict]" = OrderedDict()
NOTED: set[str] = set()

Scope = dict
Receive = Callable[[], Awaitable[dict]]
Send = Callable[[dict], Awaitable[None]]


def clamd_socket() -> str:
    return next((path for path in CLAMD_SOCKETS if os.path.exists(path)), "")


def engines() -> dict:
    return {"native": BIN.exists(), "clamav": bool(clamd_socket())}


def clamd_scan(data: bytes) -> str:
    path = clamd_socket()
    if not path or len(data) > 24 * 1024 * 1024:
        return ""
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
            sock.settimeout(20)
            sock.connect(path)
            sock.sendall(b"zINSTREAM\0")
            for start in range(0, len(data), 65536):
                chunk = data[start:start + 65536]
                sock.sendall(struct.pack(">I", len(chunk)) + chunk)
            sock.sendall(struct.pack(">I", 0))
            reply = b""
            while not reply.endswith(b"\0") and len(reply) < 512:
                piece = sock.recv(512)
                if not piece:
                    break
                reply += piece
    except OSError:
        return ""
    text = reply.rstrip(b"\0").decode("utf-8", "replace")
    return text.removeprefix("stream:").removesuffix("FOUND").strip() if text.endswith("FOUND") else ""


def fallback(name: str, data: bytes) -> dict:
    findings = []
    eicar = "".join(("X5O!P%@AP[4\\PZX54(P^)7CC)7}$", "EICAR-STANDARD-ANTIVIRUS-TEST-FILE", "!$H+H*")).encode()
    if eicar in data:
        findings.append({"code": "eicar_test_signature", "severity": "critical", "detail": "firma standard di prova"})
    executable = data[:2] == b"MZ" or data[:4] == b"\x7fELF"
    if executable and name.lower().rsplit(".", 1)[-1] in ("jpg", "jpeg", "png", "gif", "pdf", "txt", "doc", "docx", "xls", "xlsx", "mp3", "mp4"):
        findings.append({"code": "disguised_executable", "severity": "critical", "detail": "eseguibile camuffato"})
    verdict = "malicious" if findings else "clean"
    return {"name": name, "kind": "other", "size": len(data), "verdict": verdict, "findings": findings}


def native_scan(name: str, data: bytes) -> dict | None:
    if not BIN.exists():
        return None
    try:
        done = subprocess.run([str(BIN), "--name", name, "-"], input=data, capture_output=True, timeout=30, check=False)
        return json.loads(done.stdout) if done.returncode in (0, 10, 20) else None
    except (OSError, ValueError, subprocess.SubprocessError):
        return None


def scan_bytes(name: str, data: bytes) -> dict:
    digest = hashlib.sha256(data).hexdigest()
    key = f"{digest}:{name}"
    if key in SEEN:
        SEEN.move_to_end(key)
        return SEEN[key]
    report = native_scan(name, data)
    if report is None:
        STATS["errors"] += 0 if BIN.exists() is False else 1
        report = fallback(name, data)
    virus = clamd_scan(data)
    if virus:
        report["findings"].insert(0, {"code": "antivirus_signature", "severity": "critical", "detail": virus[:120]})
        report["verdict"] = "malicious"
    report["sha256"] = digest
    SEEN[key] = report
    while len(SEEN) > 256:
        SEEN.popitem(last=False)
    return report


def quarantine(report: dict, data: bytes, source: str) -> None:
    QUARANTINE.mkdir(parents=True, exist_ok=True)
    os.chmod(QUARANTINE, 0o700)
    digest = report["sha256"]
    sample = QUARANTINE / f"{digest}.quarantine"
    if not sample.exists():
        sample.write_bytes(data)
        os.chmod(sample, 0o600)
    meta = {"id": digest, "name": report["name"][:120], "size": report["size"], "at": int(time.time()), "source": source[:120],
            "verdict": report["verdict"], "findings": [f["code"] for f in report["findings"]][:12]}
    (QUARANTINE / f"{digest}.json").write_text(json.dumps(meta), encoding="utf-8")
    prune()


def listing() -> list[dict]:
    items = []
    for path in sorted(QUARANTINE.glob("*.json")) if QUARANTINE.is_dir() else []:
        try:
            items.append(json.loads(path.read_text(encoding="utf-8")))
        except (OSError, ValueError):
            continue
    return sorted(items, key=lambda item: item.get("at", 0), reverse=True)


def release(identifier: str) -> bool:
    if len(identifier) != 64 or any(c not in "0123456789abcdef" for c in identifier):
        return False
    found = False
    for suffix in (".quarantine", ".json"):
        target = QUARANTINE / f"{identifier}{suffix}"
        if target.exists():
            target.unlink()
            found = True
    return found


def prune() -> None:
    items = listing()
    total = 0
    for index, item in enumerate(items):
        size = int(item.get("size", 0))
        total += size
        if index >= KEEP_ITEMS or total > KEEP_BYTES:
            release(str(item.get("id", "")))


def header(scope: Scope, name: bytes) -> str:
    for key, value in scope.get("headers") or ():
        if key == name:
            return value.decode("latin-1")
    return ""


def parts(body: bytes, content_type: str, fallback_name: str) -> list[tuple[str, bytes]]:
    marker = "boundary="
    if "multipart/" not in content_type or marker not in content_type:
        return [(fallback_name, body)]
    boundary = content_type.split(marker, 1)[1].split(";")[0].strip().strip('"').encode("latin-1", "ignore")
    out = []
    for chunk in body.split(b"--" + boundary):
        head, separator, payload = chunk.partition(b"\r\n\r\n")
        if not separator:
            continue
        disposition = head.decode("latin-1", "replace")
        name = ""
        if "filename=" in disposition:
            name = disposition.split("filename=", 1)[1].split("\r\n")[0].split(";")[0].strip().strip('"')
        out.append((os.path.basename(name) or fallback_name, payload.removesuffix(b"\r\n")))
    return out or [(fallback_name, body)]


class ContentGuard:

    def __init__(self, app) -> None:
        self.app = app
        self.used = 0

    def guarded(self, scope: Scope) -> bool:
        if scope.get("type") != "http" or scope.get("method", "GET").upper() not in UNSAFE:
            return False
        return header(scope, b"content-type").lower().startswith(TYPES)

    async def __call__(self, scope: Scope, receive: Receive, send: Send) -> None:
        if not self.guarded(scope):
            await self.app(scope, receive, send)
            return
        declared = header(scope, b"content-length")
        size = int(declared) if declared.isdigit() else LIMIT
        if size > LIMIT:
            STATS["oversize"] += 1
            await self.app(scope, receive, send)
            return
        if self.used + size > BUDGET:
            await self.reject(send, 503, "Server occupato: riprova tra poco", "security.scan_busy", [])
            return
        self.used += size
        try:
            await self.inspect(scope, receive, send)
        finally:
            self.used -= size

    async def inspect(self, scope: Scope, receive: Receive, send: Send) -> None:
        buffered: list[dict] = []
        body = bytearray()
        exceeded = False
        more = True
        while more:
            message = await receive()
            buffered.append(message)
            if message["type"] != "http.request":
                break
            body.extend(message.get("body", b""))
            more = message.get("more_body", False)
            if len(body) > LIMIT:
                exceeded = True
                break
        if exceeded:
            STATS["oversize"] += 1
        else:
            blocked = await self.verdict(scope, bytes(body))
            if blocked is not None:
                await self.reject(send, 422, "Contenuto bloccato per sicurezza", "security.content_blocked", blocked)
                return
        pending = list(buffered)

        async def replay() -> dict:
            return pending.pop(0) if pending else await receive()

        await self.app(scope, replay, send)

    async def verdict(self, scope: Scope, body: bytes) -> list[str] | None:
        fallback_name = os.path.basename(scope.get("path", "")) or "upload"
        source = scope.get("path", "")
        for name, data in parts(body, header(scope, b"content-type"), fallback_name):
            if not data:
                continue
            report = await asyncio.to_thread(scan_bytes, name, data)
            STATS["scanned"] += 1
            if report["verdict"] == "malicious":
                STATS["blocked"] += 1
                await asyncio.to_thread(quarantine, report, data, source)
                self.note("ERROR", report, source)
                return [f["code"] for f in report["findings"]][:8]
            if report["verdict"] == "suspicious":
                STATS["suspicious"] += 1
                self.note("WARN", report, source)
        return None

    @staticmethod
    def note(level: str, report: dict, source: str) -> None:
        if report["sha256"] in NOTED and level == "WARN":
            return
        NOTED.add(report["sha256"])
        codes = ", ".join(f["code"] for f in report["findings"][:4])
        try:
            from state import store
            store.event(level, f"Scansione contenuti: «{report['name'][:60]}» {report['verdict']} su {source[:60]} ({codes})", "security")
        except Exception:
            log.warning("Evento di scansione non registrato")

    @staticmethod
    async def reject(send: Send, status: int, detail: str, code: str, findings: list[str]) -> None:
        body = json.dumps({"detail": detail, "code": code, "findings": findings}).encode()
        await send({"type": "http.response.start", "status": status,
                    "headers": [(b"content-type", b"application/json"), (b"content-length", str(len(body)).encode()), (b"cache-control", b"no-store")]})
        await send({"type": "http.response.body", "body": body})
