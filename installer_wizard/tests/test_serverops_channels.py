import http.server
import json
import ssl
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

from agenti.serverops import channels, executor, keystore as ks, rest, service
from tests.serverops_support import _certificate

TOKEN = "tok-Z9x-secret-77"
SEEN: list[dict] = []


class _Handler(http.server.BaseHTTPRequestHandler):
    def _reply(self):
        length = int(self.headers.get("Content-Length") or 0)
        body = self.rfile.read(length).decode() if length else ""
        SEEN.append({"method": self.command, "path": self.path, "auth": self.headers.get("Authorization"), "body": body})
        payload = json.dumps({"ok": True, "echo": TOKEN if self.path == "/leak" else "x"}).encode()
        self.send_response(200 if self.headers.get("Authorization") == f"Bearer {TOKEN}" else 401)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    do_GET = do_POST = do_DELETE = _reply

    def log_message(self, *args):
        return


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class ApiChannelCase(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        patches = {"ROOT": base / "serverops", "KEY": base / "serverops.key", "VAULT_FILE": base / "serverops" / "vault.sealed", "PINS_FILE": base / "serverops" / "pins.sealed", "LEDGER_KEY": base / "ledger.key", "LEDGER_FILE": base / "serverops" / "ledger.jsonl"}
        for name, value in patches.items():
            patcher = mock.patch.object(ks, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        ks.keystore._inner = None
        ks.audit._inner = None
        SEEN.clear()
        cert_file, key_file, self.fingerprint = _certificate(base)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert_file, key_file)
        self.server = http.server.HTTPServer(("127.0.0.1", 0), _Handler)
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        self.port = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)
        service.store_credential("rt", "token", "127.0.0.1", "admin", TOKEN, 600_000, 20)

    def test_split_rejects_bad_commands(self):
        self.assertEqual(rest.split("GET /api/v1"), ("GET", "/api/v1"))
        for bad in ("TRACE /x", "GET http://evil/x", "GET /a b", "GET", "GET /\r\nHost: x"):
            with self.assertRaises(ValueError):
                rest.split(bad)

    async def test_unpinned_host_is_refused_without_sending_token(self):
        out = await executor.execute("rt", "127.0.0.1", "admin", "GET /status", port=self.port, channel="api")
        self.assertEqual(out["code"], "remote.host_key_unknown")
        self.assertEqual(SEEN, [])

    async def test_changed_certificate_is_refused_without_sending_token(self):
        service.pin_host("127.0.0.1", self.port, "sha256:" + "0" * 64)
        out = await executor.execute("rt", "127.0.0.1", "admin", "GET /status", port=self.port, channel="api")
        self.assertEqual(out["code"], "remote.host_key_mismatch")
        self.assertEqual(SEEN, [])

    async def test_pinned_get_sends_bearer_and_redacts_secret(self):
        service.pin_host("127.0.0.1", self.port, "sha256:" + self.fingerprint)
        out = await executor.execute("rt", "127.0.0.1", "admin", "GET /leak", port=self.port, channel="api")
        self.assertEqual(out["status"], "ok")
        self.assertEqual(SEEN[0]["auth"], f"Bearer {TOKEN}")
        self.assertNotIn(TOKEN, json.dumps(out))
        self.assertNotIn(TOKEN, (ks.ROOT / "ledger.jsonl").read_text())

    async def test_post_is_write_and_runs_with_body(self):
        service.pin_host("127.0.0.1", self.port, "sha256:" + self.fingerprint)
        out = await executor.execute("rt", "127.0.0.1", "admin", "POST /vpn", port=self.port, channel="api", body='{"enabled": true}')
        self.assertEqual(out["status"], "ok")
        self.assertEqual(SEEN[0]["body"], '{"enabled": true}')

    async def test_delete_needs_confirmation_then_runs_once(self):
        service.pin_host("127.0.0.1", self.port, "sha256:" + self.fingerprint)
        out = await executor.execute("rt", "127.0.0.1", "admin", "DELETE /vpn/1", port=self.port, channel="api")
        self.assertEqual(out["status"], "need_confirm")
        self.assertEqual(SEEN, [])
        done = await executor.confirm(out["token"])
        self.assertEqual(done["status"], "ok")
        self.assertEqual(len(SEEN), 1)
        with self.assertRaises(ValueError):
            await executor.confirm(out["token"])

    async def test_dry_run_never_connects(self):
        out = await executor.execute("rt", "127.0.0.1", "admin", "DELETE /vpn/1", port=self.port, channel="api", dry_run=True)
        self.assertEqual(out["status"], "dry_run")
        self.assertEqual(out["plan"]["effect"], "destructive")
        self.assertEqual(SEEN, [])

    async def test_invalid_json_body_is_rejected(self):
        service.pin_host("127.0.0.1", self.port, "sha256:" + self.fingerprint)
        out = await executor.execute("rt", "127.0.0.1", "admin", "POST /vpn", port=self.port, channel="api", body="{no")
        self.assertEqual(out["status"], "error")
        self.assertEqual(SEEN, [])


class ProbeCase(unittest.IsolatedAsyncioTestCase):
    def test_score_prefers_ssh_then_api_then_web(self):
        rows = channels.score([
            {"port": 22, "open": True, "ssh": True},
            {"port": 443, "open": True, "json": True, "html": False, "form": False},
            {"port": 80, "open": True, "html": True, "form": True},
            {"port": 8443, "open": False},
        ])
        self.assertEqual([r["id"] for r in rows], ["ssh", "api", "web"])
        self.assertEqual(rows[2]["score"], 3)

    def test_score_web_only_router(self):
        rows = channels.score([{"port": 80, "open": True, "html": True, "form": True}])
        self.assertEqual(rows[0]["id"], "web")

    def test_score_nothing_open(self):
        self.assertEqual(channels.score([{"port": 22, "open": False}]), [])

    async def test_probe_rejects_invalid_host(self):
        with self.assertRaises(ValueError):
            await channels.probe("bad host;rm")

    async def test_probe_detects_json_service(self):
        server = http.server.HTTPServer(("127.0.0.1", 0), _Handler)
        port = server.server_address[1]
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        found = await __import__("asyncio").to_thread(channels._probe_port, "127.0.0.1", port)
        self.assertTrue(found["open"])
        self.assertTrue(found["json"])


if __name__ == "__main__":
    unittest.main()
