import http.server
import socket
import ssl
import tempfile
import threading
import unittest
from pathlib import Path

from agenti.serverops import verify
from tests.serverops_support import _certificate

SECURE = {"Strict-Transport-Security": "max-age=31536000", "Content-Security-Policy": "default-src 'self'; frame-ancestors 'none'",
          "X-Content-Type-Options": "nosniff", "Referrer-Policy": "no-referrer"}


def _handler(status, headers, location=""):
    class Handler(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            self.send_response(status)
            for key, value in headers.items():
                self.send_header(key, value)
            if location:
                self.send_header("Location", location)
            self.send_header("Content-Length", "2")
            self.end_headers()
            self.wfile.write(b"ok")

        def log_message(self, *args):
            return

    return Handler


class VerifyCase(unittest.IsolatedAsyncioTestCase):
    def serve(self, status=200, headers=None, location="", tls=False):
        server = http.server.HTTPServer(("127.0.0.1", 0), _handler(status, headers or {}, location))
        if tls:
            tmp = tempfile.TemporaryDirectory()
            self.addCleanup(tmp.cleanup)
            cert, key, _ = _certificate(Path(tmp.name))
            context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
            context.load_cert_chain(cert, key)
            server.socket = context.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server.server_address[1]

    def ids(self, report, status):
        return {c["id"] for c in report["checks"] if c["status"] == status}

    async def test_https_with_all_headers_passes_when_tls_is_not_enforced(self):
        port = self.serve(headers=SECURE, tls=True)
        report = await verify.verify_site(f"https://127.0.0.1:{port}/", strict_tls=False)
        self.assertIn("reachable", self.ids(report, "pass"))
        self.assertIn("tls.expiry", self.ids(report, "warn"))
        self.assertIn("tls.protocol", self.ids(report, "pass"))
        self.assertIn("header.strict-transport-security", self.ids(report, "pass"))
        self.assertIn("header.frame_protection", self.ids(report, "pass"))
        self.assertIn("tls.trusted", self.ids(report, "not_run"))
        self.assertFalse(report["verified"])

    async def test_untrusted_certificate_fails_honestly(self):
        port = self.serve(headers=SECURE, tls=True)
        report = await verify.verify_site(f"https://127.0.0.1:{port}/")
        self.assertIn("tls.trusted", self.ids(report, "fail"))
        self.assertFalse(report["verified"])

    async def test_missing_headers_fail(self):
        port = self.serve(headers={}, tls=True)
        report = await verify.verify_site(f"https://127.0.0.1:{port}/", strict_tls=False)
        failed = self.ids(report, "fail")
        self.assertTrue({"header.strict-transport-security", "header.content-security-policy", "header.x-content-type-options", "header.frame_protection"} <= failed)

    async def test_http_redirect_to_https_is_checked(self):
        good = await verify.verify_site(f"http://127.0.0.1:{self.serve(status=301, location='https://example.org/')}/")
        self.assertIn("redirect.https", self.ids(good, "pass"))
        bad = await verify.verify_site(f"http://127.0.0.1:{self.serve(status=200)}/")
        self.assertIn("redirect.https", self.ids(bad, "fail"))
        self.assertIn("header.strict-transport-security", self.ids(bad, "not_run"))
        self.assertFalse(bad["verified"])

    async def test_unreachable_site_reports_failure_without_other_claims(self):
        with socket.socket() as probe:
            probe.bind(("127.0.0.1", 0))
            port = probe.getsockname()[1]
        report = await verify.verify_site(f"http://127.0.0.1:{port}/")
        self.assertEqual([c["id"] for c in report["checks"]], ["reachable"])
        self.assertEqual(report["checks"][0]["status"], "fail")
        self.assertFalse(report["verified"])

    async def test_invalid_targets_are_refused(self):
        for bad in ("ftp://example.org", "javascript:alert(1)", "https://", "http://a b", "http://exa mple.org:99999"):
            with self.assertRaises(verify.VerifyError):
                await verify.verify_site(bad)


if __name__ == "__main__":
    unittest.main()
