import tempfile
import unittest
from pathlib import Path
from unittest import mock

from fastapi import FastAPI, Request
from fastapi.testclient import TestClient

import content_guard
from access import require_admin
from agenti.firewall import scan_api

EICAR = (r"X5O!P%@AP[4\PZX54(P^)7CC)7}$" + "EICAR-STANDARD-ANTIVIRUS-TEST-FILE" + r"!$H+H*").encode()
REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-scan"


def multipart(name: str, data: bytes) -> tuple[bytes, str]:
    boundary = "xBOUNDARYx"
    head = f'--{boundary}\r\nContent-Disposition: form-data; name="f"; filename="{name}"\r\n\r\n'.encode()
    return head + data + f"\r\n--{boundary}--\r\n".encode(), f"multipart/form-data; boundary={boundary}"


class Sandbox(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        for target, value in (("QUARANTINE", self.tmp / "q"), ("BIN", self.tmp / "missing")):
            patcher = mock.patch.object(content_guard, target, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        content_guard.SEEN.clear()
        content_guard.NOTED.clear()
        for key in content_guard.STATS:
            content_guard.STATS[key] = 0
        app = FastAPI()

        @app.post("/upload")
        async def upload(request: Request):
            return {"size": len(await request.body())}

        self.client = TestClient(content_guard.ContentGuard(app))


class MiddlewareTests(Sandbox):
    def test_eicar_is_blocked_and_quarantined(self):
        body, ctype = multipart("note.txt", EICAR)
        reply = self.client.post("/upload", content=body, headers={"content-type": ctype})
        self.assertEqual(reply.status_code, 422)
        self.assertEqual(reply.json()["code"], "security.content_blocked")
        self.assertEqual(len(content_guard.listing()), 1)
        self.assertEqual(content_guard.STATS["blocked"], 1)

    def test_clean_upload_passes_with_body_replayed(self):
        body, ctype = multipart("note.txt", b"ciao mondo")
        reply = self.client.post("/upload", content=body, headers={"content-type": ctype})
        self.assertEqual(reply.status_code, 200)
        self.assertEqual(reply.json()["size"], len(body))

    def test_json_bodies_are_not_buffered(self):
        reply = self.client.post("/upload", content=b"{}", headers={"content-type": "application/json"})
        self.assertEqual(reply.status_code, 200)
        self.assertEqual(content_guard.STATS["scanned"], 0)

    def test_disguised_executable_is_blocked(self):
        body, ctype = multipart("foto.jpg", b"MZ" + b"\x90" * 200)
        reply = self.client.post("/upload", content=body, headers={"content-type": ctype})
        self.assertEqual(reply.status_code, 422)

    def test_budget_exhaustion_returns_503(self):
        with mock.patch.object(content_guard, "BUDGET", 1):
            body, ctype = multipart("a.txt", b"abc")
            reply = self.client.post("/upload", content=body, headers={"content-type": ctype})
        self.assertEqual(reply.status_code, 503)

    def test_oversize_declared_is_counted_and_passed(self):
        with mock.patch.object(content_guard, "LIMIT", 10):
            body, ctype = multipart("a.txt", b"abcdefghijklmnop")
            reply = self.client.post("/upload", content=body, headers={"content-type": ctype})
        self.assertEqual(reply.status_code, 200)
        self.assertEqual(content_guard.STATS["oversize"], 1)


class HelperTests(Sandbox):
    def test_multipart_parts(self):
        body, ctype = multipart("../../a.exe", b"data")
        self.assertEqual(content_guard.parts(body, ctype, "x"), [("a.exe", b"data")])

    def test_release_validates_identifier(self):
        self.assertFalse(content_guard.release("../etc/passwd"))
        self.assertFalse(content_guard.release("a" * 64))

    def test_quarantine_prune(self):
        with mock.patch.object(content_guard, "KEEP_ITEMS", 2):
            for index in range(4):
                data = EICAR + bytes([index])
                report = content_guard.scan_bytes("a.txt", data)
                report["verdict"] = "malicious"
                content_guard.quarantine(report, data, "t")
        self.assertLessEqual(len(content_guard.listing()), 2)


class ApiTests(Sandbox):
    def setUp(self):
        super().setUp()
        app = FastAPI()
        app.include_router(scan_api.router)
        app.dependency_overrides[require_admin] = lambda: "admin"
        self.api = TestClient(app)

    def test_status_and_release(self):
        body, ctype = multipart("note.txt", EICAR)
        self.client.post("/upload", content=body, headers={"content-type": ctype})
        data = self.api.get("/api/firewall/scan").json()
        self.assertEqual(data["stats"]["blocked"], 1)
        identifier = data["quarantine"][0]["id"]
        self.assertEqual(self.api.delete(f"/api/firewall/scan/quarantine/{identifier}", headers={"X-Nuxiva-Request": "1"}).status_code, 200)
        self.assertEqual(self.api.delete(f"/api/firewall/scan/quarantine/{identifier}", headers={"X-Nuxiva-Request": "1"}).status_code, 404)


@unittest.skipUnless(REAL_BIN.exists(), "nuxiva-scan non compilato")
class NativeTests(Sandbox):
    def test_real_binary_flags_eicar(self):
        with mock.patch.object(content_guard, "BIN", REAL_BIN):
            report = content_guard.scan_bytes("a.txt", EICAR)
        self.assertEqual(report["verdict"], "malicious")


if __name__ == "__main__":
    unittest.main()
