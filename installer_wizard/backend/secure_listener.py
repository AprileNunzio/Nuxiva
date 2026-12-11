import asyncio
import contextlib
import functools
import ipaddress
import logging
import socket
import ssl
import threading
from dataclasses import dataclass, field
from pathlib import Path
from urllib.parse import quote

import uvicorn

import https_guard
import tls

log = logging.getLogger("nuxiva.secure")

TLS_HANDSHAKE = 0x16
SNIFF_TIMEOUT = 10.0
HANDSHAKE_TIMEOUT = 10.0
HEAD_LIMIT = 8192
PENDING = 256
REFRESH_SECONDS = 3600.0
CIPHERS = "ECDHE+AESGCM:ECDHE+CHACHA20"
PATH_SAFE = "/-._~%!$&'()*+,;=:@"
QUERY_SAFE = "=&-._~%+/?:@!$'()*,;"
SECURITY_HEADERS = (
    "Cache-Control: no-store\r\n"
    "Connection: close\r\n"
    "Content-Length: 0\r\n"
    "X-Content-Type-Options: nosniff\r\n"
    "Referrer-Policy: no-referrer\r\n"
)
BAD_REQUEST = ("HTTP/1.1 400 Bad Request\r\n" + SECURITY_HEADERS + "\r\n").encode("ascii")


def hardened_context(cert: Path, key: Path) -> ssl.SSLContext:
    context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
    context.minimum_version = ssl.TLSVersion.TLSv1_2
    context.set_ciphers(CIPHERS)
    context.options |= ssl.OP_NO_COMPRESSION | ssl.OP_NO_RENEGOTIATION | ssl.OP_CIPHER_SERVER_PREFERENCE
    context.options |= ssl.OP_SINGLE_ECDH_USE | ssl.OP_NO_TICKET
    context.set_alpn_protocols(["http/1.1"])
    context.load_cert_chain(str(cert), str(key))
    return context


def loopback(address: str) -> bool:
    try:
        parsed = ipaddress.ip_address(address.split("%", 1)[0])
    except ValueError:
        return False
    mapped = getattr(parsed, "ipv4_mapped", None)
    return parsed.is_loopback or bool(mapped and mapped.is_loopback)


def _head_parts(head: bytes) -> tuple[str, str]:
    lines = head.split(b"\r\n")
    parts = lines[0].split(b" ")
    if len(parts) != 3 or not parts[2].startswith(b"HTTP/1."):
        return "", ""
    host = ""
    for line in lines[1:]:
        name, separator, value = line.partition(b":")
        if separator and name.strip().lower() == b"host":
            if host:
                return "", ""
            host = value.strip().decode("latin-1")
    return parts[1].decode("latin-1"), host


def redirect_response(head: bytes, port: int) -> bytes:
    target, host = _head_parts(head)
    safe = https_guard.safe_host(host)
    if not safe or not target.startswith("/") or target.startswith("//"):
        return BAD_REQUEST
    path, _, query = target.partition("?")
    authority = safe if port == 443 else f"{safe}:{port}"
    location = f"https://{authority}{quote(path, safe=PATH_SAFE)}"
    if query:
        location = f"{location}?{quote(query, safe=QUERY_SAFE)}"
    return (f"HTTP/1.1 308 Permanent Redirect\r\nLocation: {location}\r\n" + SECURITY_HEADERS + "\r\n").encode("latin-1")


@dataclass
class Certificate:
    directory: Path
    context: ssl.SSLContext | None = None
    stamp: float = 0.0
    fingerprint: str = ""
    lock: threading.Lock = field(default_factory=threading.Lock)

    def prepare(self) -> tls.Material:
        with self.lock:
            return tls.ensure_certificates(self.directory, tls.local_names(), tls.local_addresses())

    def apply(self, material: tls.Material) -> ssl.SSLContext:
        stamp = material.cert.stat().st_mtime
        if self.context is None:
            self.context = hardened_context(material.cert, material.key)
        elif stamp != self.stamp:
            self.context.load_cert_chain(str(material.cert), str(material.key))
        if stamp != self.stamp:
            self.fingerprint = tls.fingerprint(material.cert)
            log.info("Certificato HTTPS pronto, impronta SHA-256 %s", self.fingerprint)
        self.stamp = stamp
        return self.context

    def ensure(self) -> ssl.SSLContext:
        return self.apply(self.prepare())


class SecureListener:

    def __init__(self, sock: socket.socket, port: int, create_protocol, certificate: Certificate, plain_allowed) -> None:
        self.sock = sock
        self.port = port
        self.create_protocol = create_protocol
        self.certificate = certificate
        self.plain_allowed = plain_allowed
        self.gate = asyncio.Semaphore(PENDING)
        self.tasks: set[asyncio.Task] = set()
        self.loop = asyncio.get_running_loop()
        self.accepting = self.loop.create_task(self._accept())
        self.refreshing = self.loop.create_task(self._refresh())

    async def _accept(self) -> None:
        while True:
            await self.gate.acquire()
            try:
                conn, address = await self.loop.sock_accept(self.sock)
            except OSError as exc:
                self.gate.release()
                if self.sock.fileno() < 0:
                    return
                log.warning("Connessione non accettata sulla porta %d: %s", self.port, exc)
                await asyncio.sleep(0.2)
                continue
            except asyncio.CancelledError:
                self.gate.release()
                raise
            conn.setblocking(False)
            task = self.loop.create_task(self._route(conn, str(address[0])))
            self.tasks.add(task)
            task.add_done_callback(self.tasks.discard)

    async def _refresh(self) -> None:
        while True:
            await asyncio.sleep(REFRESH_SECONDS)
            try:
                self.certificate.apply(await asyncio.to_thread(self.certificate.prepare))
            except Exception:
                log.exception("Rinnovo del certificato HTTPS non riuscito")

    async def _readable(self, conn: socket.socket) -> None:
        ready = self.loop.create_future()
        self.loop.add_reader(conn.fileno(), lambda: ready.done() or ready.set_result(None))
        try:
            await asyncio.wait_for(ready, SNIFF_TIMEOUT)
        finally:
            self.loop.remove_reader(conn.fileno())

    async def _route(self, conn: socket.socket, client: str) -> None:
        handed = False
        try:
            await self._readable(conn)
            first = conn.recv(1, socket.MSG_PEEK)
            if not first:
                return
            if first[0] == TLS_HANDSHAKE:
                context = self.certificate.context
                if context is None:
                    return
                await self.loop.connect_accepted_socket(self.create_protocol, conn, ssl=context,
                                                        ssl_handshake_timeout=HANDSHAKE_TIMEOUT)
                handed = True
            elif loopback(client) or self.plain_allowed():
                await self.loop.connect_accepted_socket(self.create_protocol, conn)
                handed = True
            else:
                await self._redirect(conn)
        except (asyncio.TimeoutError, OSError, ssl.SSLError):
            pass
        finally:
            self.gate.release()
            if not handed:
                conn.close()

    async def _redirect(self, conn: socket.socket) -> None:
        head = b""
        deadline = self.loop.time() + SNIFF_TIMEOUT
        while b"\r\n\r\n" not in head:
            if len(head) >= HEAD_LIMIT:
                await self.loop.sock_sendall(conn, BAD_REQUEST)
                return
            remaining = deadline - self.loop.time()
            if remaining <= 0:
                return
            chunk = await asyncio.wait_for(self.loop.sock_recv(conn, HEAD_LIMIT - len(head)), remaining)
            if not chunk:
                return
            head += chunk
        await self.loop.sock_sendall(conn, redirect_response(head.split(b"\r\n\r\n", 1)[0], self.port))

    def close(self) -> None:
        self.accepting.cancel()
        self.refreshing.cancel()
        with contextlib.suppress(OSError):
            self.sock.close()

    async def wait_closed(self) -> None:
        for task in (self.accepting, self.refreshing, *self.tasks):
            task.cancel()
        for task in (self.accepting, self.refreshing, *list(self.tasks)):
            with contextlib.suppress(asyncio.CancelledError, Exception):
                await task


def bind(host: str, port: int, backlog: int) -> socket.socket:
    sock = socket.create_server((host, port), family=socket.AF_INET, backlog=backlog)
    sock.setblocking(False)
    return sock


class SecureServer(uvicorn.Server):

    def __init__(self, config: uvicorn.Config, certificate: Certificate) -> None:
        super().__init__(config)
        self.certificate = certificate

    async def startup(self, sockets=None) -> None:
        await super().startup(sockets=[])
        config = self.config
        create = functools.partial(config.http_protocol_class, config=config, server_state=self.server_state,
                                   app_state=self.lifespan.state)
        try:
            sock = bind(config.host, config.port, config.backlog)
        except OSError as exc:
            log.error("Porta %d non disponibile: %s", config.port, exc)
            await self.lifespan.shutdown()
            raise SystemExit(3) from exc
        self.servers = [SecureListener(sock, config.port, create, self.certificate, lambda: not https_guard.enforced())]
        log.info("In ascolto su %s:%d con HTTPS automatico", config.host, config.port)


CERTIFICATES: dict[Path, Certificate] = {}


def certificate_for(directory: Path) -> Certificate:
    return CERTIFICATES.setdefault(directory.resolve(), Certificate(directory))


def server(app, port: int, directory: Path) -> uvicorn.Server | None:
    certificate = certificate_for(directory)
    try:
        certificate.ensure()
    except Exception as exc:
        log.warning("HTTPS non disponibile sulla porta %d: %s", port, exc)
        return None
    config = uvicorn.Config(app, host="0.0.0.0", port=port, log_level="warning", timeout_graceful_shutdown=3,
                            server_header=False)
    return SecureServer(config, certificate)
