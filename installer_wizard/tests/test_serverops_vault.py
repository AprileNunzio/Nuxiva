import tempfile
import unittest
from pathlib import Path
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from agenti.serverops import api, keystore as ks, service
from access import require_admin

HEADERS = {"X-Nuxiva-Request": "1"}
FP = "SHA256:" + "A" * 43


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class VaultCase(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        for name, value in (("ROOT", base / "serverops"), ("KEY", base / "serverops.key"), ("VAULT_FILE", base / "serverops" / "vault.sealed"), ("PINS_FILE", base / "serverops" / "pins.sealed"), ("LEDGER_KEY", base / "ledger.key"), ("LEDGER_FILE", base / "serverops" / "ledger.jsonl")):
            patcher = mock.patch.object(ks, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        self.base = base
        ks.keystore._inner = None
        ks.audit._inner = None
        self.addCleanup(setattr, ks.keystore, "_inner", None)
        self.addCleanup(setattr, ks.audit, "_inner", None)

    def test_secret_roundtrip_and_encryption_at_rest(self):
        service.store_credential("web-1", "password", "example.org", "deploy", "hunter2-xyz")
        raw = (self.base / "serverops" / "vault.sealed").read_bytes()
        self.assertNotIn(b"hunter2-xyz", raw)
        self.assertEqual(service.lease("web-1", "example.org", "deploy"), b"hunter2-xyz")

    def test_state_survives_reload(self):
        service.store_credential("web-1", "token", "example.org", "deploy", "tok-123", max_uses=3)
        service.pin_host("example.org", 22, FP)
        ks.keystore._inner = None
        self.assertEqual(service.credentials()[0]["remaining_uses"], 3)
        self.assertEqual(service.verify_host("example.org", 22, FP), "trusted")
        self.assertEqual(service.verify_host("example.org", 22, "SHA256:" + "B" * 43), "mismatch")

    def test_revocation_and_wrong_host(self):
        service.store_credential("web-1", "password", "example.org", "deploy", "pw")
        with self.assertRaises(ValueError):
            service.lease("web-1", "other.example", "deploy")
        service.revoke("web-1")
        with self.assertRaises(ValueError) as caught:
            service.lease("web-1", "example.org", "deploy")
        self.assertEqual(str(caught.exception), "remote.revoked")

    def test_tampered_file_is_rejected(self):
        service.store_credential("web-1", "password", "example.org", "deploy", "pw")
        path = self.base / "serverops" / "vault.sealed"
        data = bytearray(path.read_bytes())
        data[len(data) // 2] ^= 1
        path.write_bytes(bytes(data))
        ks.keystore._inner = None
        with self.assertRaises(ValueError):
            service.credentials()

    def test_redaction(self):
        out = service.redact("ok pwd=abc and hunter2-xyz", [b"hunter2-xyz"])
        self.assertNotIn("hunter2-xyz", out)
        self.assertNotIn("abc", out)

    def test_api_never_returns_secret(self):
        app = FastAPI()
        app.include_router(api.admin_routes)
        app.dependency_overrides[require_admin] = lambda: "admin"
        client = TestClient(app)
        body = {"id": "web-1", "kind": "password", "host": "example.org", "user": "deploy", "secret": "topsecret-77", "ttl_minutes": 5, "max_uses": 2}
        self.assertEqual(client.post("/api/serverops/credentials", json=body, headers=HEADERS).status_code, 200)
        listing = client.get("/api/serverops/credentials", headers=HEADERS)
        self.assertNotIn("topsecret-77", listing.text)
        self.assertEqual(listing.json()["items"][0]["status"], "active")
        bad = client.post("/api/serverops/credentials", json={**body, "host": "a b"}, headers=HEADERS)
        self.assertEqual(bad.status_code, 400)
        self.assertEqual(bad.json()["detail"], "remote.invalid.host")
        self.assertEqual(client.post("/api/serverops/hosts", json={"host": "example.org", "port": 22, "fingerprint": FP}, headers=HEADERS).status_code, 200)
        self.assertEqual(client.get("/api/serverops/hosts", headers=HEADERS).json()["items"][0]["endpoint"], "example.org:22")

    def test_api_exec_dry_run_and_pending(self):
        app = FastAPI()
        app.include_router(api.admin_routes)
        app.dependency_overrides[require_admin] = lambda: "admin"
        client = TestClient(app)
        body = {"credential": "web-1", "host": "example.org", "user": "deploy", "command": "rm -rf /srv", "dry_run": True}
        out = client.post("/api/serverops/exec", json=body, headers=HEADERS).json()
        self.assertEqual(out["status"], "dry_run")
        self.assertEqual(out["plan"]["effect"], "destructive")
        self.assertEqual(client.get("/api/serverops/pending", headers=HEADERS).json()["mode"], "permissive")
        bad = client.post("/api/serverops/exec", json={**body, "channel": "telnet"}, headers=HEADERS)
        self.assertEqual(bad.status_code, 400)
        self.assertEqual(client.post("/api/serverops/confirm/nope", headers=HEADERS).status_code, 400)
        self.assertEqual(len(client.get("/api/serverops/audit", headers=HEADERS).json()["items"]), 1)


if __name__ == "__main__":
    unittest.main()
