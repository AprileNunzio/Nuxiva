import ast
import asyncio
import socket
import ssl
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import uvicorn
from fastapi.testclient import TestClient

import nuxiva_supervisor
import origin_guard
import secure_listener

ROOT = Path(__file__).resolve().parent.parent
ADMIN_ONLY = {"require_admin"}


def public_handlers_needing_admin() -> list[str]:
    found = []
    for path in ROOT.rglob("*.py"):
        if "tests" in path.parts:
            continue
        try:
            tree = ast.parse(path.read_text(encoding="utf-8"))
        except (SyntaxError, UnicodeDecodeError):
            continue
        for node in ast.walk(tree):
            if not isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)):
                continue
            public = any(isinstance(d, ast.Call) and isinstance(d.func, ast.Attribute)
                         and isinstance(d.func.value, ast.Name) and d.func.value.id == "public_routes"
                         for d in node.decorator_list)
            names = {n.id for n in ast.walk(node) if isinstance(n, ast.Name)}
            if public and names & ADMIN_ONLY:
                found.append(f"{path.relative_to(ROOT)}:{node.lineno}")
    return found


def free_port() -> int:
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


async def echo_scheme(scope, receive, send):
    if scope["type"] == "lifespan":
        while True:
            kind = (await receive())["type"]
            await send({"type": f"{kind}.complete"})
            if kind == "lifespan.shutdown":
                return
    body = scope["scheme"].encode()
    await send({"type": "http.response.start", "status": 200, "headers": [(b"content-length", str(len(body)).encode())]})
    await send({"type": "http.response.body", "body": body})


async def exchange(port: int, request: bytes, context: ssl.SSLContext | None = None) -> bytes:
    reader, writer = await asyncio.open_connection("127.0.0.1", port, ssl=context,
                                                   server_hostname="localhost" if context else None)
    writer.write(request)
    await writer.drain()
    data = await asyncio.wait_for(reader.read(4096), 10)
    writer.close()
    return data


class PublicPortTest(unittest.TestCase):
    def test_admin_is_not_reachable_from_the_public_port(self):
        client = TestClient(nuxiva_supervisor.public)
        for path in ("/admin", "/admin/", "/admin/api/state", "/admin/api/auth/login"):
            with self.subTest(path=path):
                self.assertEqual(client.get(path).status_code, 404)
        self.assertEqual(client.post("/admin/api/auth/login", json={}, headers={"X-Nuxiva-Request": "1"}).status_code, 404)

    def test_public_app_has_no_admin_mount(self):
        names = {getattr(route, "name", "") for route in nuxiva_supervisor.public.routes}
        self.assertNotIn("remote-admin", names)
        self.assertFalse(any(getattr(route, "path", "") == "/admin" for route in nuxiva_supervisor.public.routes))

    def test_no_public_route_asks_for_an_admin_session(self):
        self.assertEqual(public_handlers_needing_admin(), [])

    def test_store_changes_live_only_on_the_admin_port(self):
        client = TestClient(nuxiva_supervisor.public)
        self.assertEqual(client.post("/api/store/apps/x/install", headers={"X-Nuxiva-Request": "1"}).status_code, 404)


class RedirectTest(unittest.TestCase):
    def location(self, head: bytes, port: int = 8080) -> bytes:
        return secure_listener.redirect_response(head, port)

    def test_plain_request_goes_to_https_on_the_same_port(self):
        reply = self.location(b"GET /apps/people?a=1&b=2 HTTP/1.1\r\nHost: 192.168.1.5:8080")
        self.assertTrue(reply.startswith(b"HTTP/1.1 308"))
        self.assertIn(b"Location: https://192.168.1.5:8080/apps/people?a=1&b=2\r\n", reply)
        self.assertIn(b"Cache-Control: no-store", reply)

    def test_default_tls_port_is_omitted(self):
        self.assertIn(b"Location: https://casa.local/\r\n", self.location(b"GET / HTTP/1.1\r\nHost: casa.local", 443))

    def test_hostile_requests_get_bad_request(self):
        for head in (b"GET / HTTP/1.1\r\nHost: evil.com/@x", b"GET http://evil.com/ HTTP/1.1\r\nHost: a.local",
                     b"GET //evil.com HTTP/1.1\r\nHost: a.local", b"GET / HTTP/1.1",
                     b"GET / HTTP/1.1\r\nHost: a.local\r\nHost: b.local", b"garbage"):
            with self.subTest(head=head):
                self.assertTrue(self.location(head).startswith(b"HTTP/1.1 400"))

    def test_header_injection_is_encoded(self):
        reply = self.location(b"GET /a\nSet-Cookie:x HTTP/1.1\r\nHost: a.local")
        self.assertNotIn(b"\nSet-Cookie", reply)


class OriginTest(unittest.TestCase):
    def scope(self, origin: str, host: str = "192.168.1.5:8080", site: str = "", method: str = "POST"):
        headers = [(b"host", host.encode()), (b"origin", origin.encode())]
        if site:
            headers.append((b"sec-fetch-site", site.encode()))
        return {"type": "http", "scheme": "https", "method": method, "headers": headers}

    def test_public_page_cannot_post_to_the_admin_port(self):
        self.assertFalse(origin_guard.same_origin(self.scope("http://192.168.1.5")))
        self.assertFalse(origin_guard.same_origin(self.scope("https://192.168.1.5")))
        self.assertFalse(origin_guard.same_origin(self.scope("https://192.168.1.5:8080", site="same-site")))

    def test_admin_page_can_post_to_itself(self):
        self.assertTrue(origin_guard.same_origin(self.scope("https://192.168.1.5:8080", site="same-origin")))
        self.assertTrue(origin_guard.same_origin(self.scope("https://casa.local", host="casa.local")))
        self.assertTrue(origin_guard.same_origin(self.scope("http://evil", method="GET")))


class SecureListenerTest(unittest.TestCase):
    def test_context_refuses_old_protocols_and_compression(self):
        with tempfile.TemporaryDirectory() as tmp:
            context = secure_listener.Certificate(Path(tmp)).ensure()
        self.assertGreaterEqual(context.minimum_version, ssl.TLSVersion.TLSv1_2)
        self.assertTrue(context.options & ssl.OP_NO_COMPRESSION)
        self.assertTrue(context.options & ssl.OP_NO_RENEGOTIATION)

    def test_one_port_serves_https_and_redirects_plain_http(self):
        with tempfile.TemporaryDirectory() as tmp:
            asyncio.run(self.scenario(Path(tmp)))

    async def scenario(self, directory: Path) -> None:
        port = free_port()
        config = uvicorn.Config(echo_scheme, host="127.0.0.1", port=port, log_level="error", lifespan="on")
        certificate = secure_listener.Certificate(directory)
        certificate.ensure()
        self.assertRegex(certificate.fingerprint, r"^([0-9A-F]{2}:){31}[0-9A-F]{2}$")
        server = secure_listener.SecureServer(config, certificate)
        task = asyncio.create_task(server.serve())
        try:
            for _ in range(250):
                if server.started:
                    break
                await asyncio.sleep(0.02)
            self.assertTrue(server.started)
            trust = ssl.create_default_context(cafile=str(directory / "ca.pem"))
            secure = await exchange(port, b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n", trust)
            self.assertTrue(secure.startswith(b"HTTP/1.1 200"))
            self.assertTrue(secure.endswith(b"https"))
            local = await exchange(port, b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            self.assertTrue(local.endswith(b"http"))
            with mock.patch.object(secure_listener, "loopback", return_value=False), \
                    mock.patch("https_guard.enforced", return_value=True):
                remote = await exchange(port, b"GET /x?y=1 HTTP/1.1\r\nHost: localhost:%d\r\n\r\n" % port)
            self.assertTrue(remote.startswith(b"HTTP/1.1 308"))
            self.assertIn(b"Location: https://localhost:%d/x?y=1\r\n" % port, remote)
        finally:
            server.should_exit = True
            await asyncio.wait_for(task, 10)


if __name__ == "__main__":
    unittest.main()
