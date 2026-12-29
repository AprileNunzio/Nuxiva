import hashlib
import hmac
import json
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

import access
from agenti.ai_studio.solar_link import api, client, keyfile, program, registry, tokens

KEY = bytes([7]) * 32
NONCE = "00112233445566778899aabbccddeeff"


class TokenTests(unittest.TestCase):
    def test_signature_matches_the_service_format(self):
        token = tokens.sign(KEY, "grant", "ana", "ana", ttl_ms=60_000, now_ms=1_000, nonce=NONCE)
        version, payload_hex, mac_hex = token.split(".")
        payload = bytes.fromhex(payload_hex)
        expected = hmac.new(KEY, b"nuxiva-solar-link-v1" + payload, hashlib.sha256).hexdigest()
        self.assertEqual(version, "v1")
        self.assertEqual(mac_hex, expected)
        claims = json.loads(payload)
        self.assertEqual(claims, {"aud": "solar", "exp": 61_000, "n": NONCE, "k": "grant", "uid": "ana", "name": "ana"})

    def test_known_vector_for_the_rust_verifier(self):
        token = tokens.sign(KEY, "grant", "ana", "ana", ttl_ms=60_000, now_ms=1_000, nonce=NONCE)
        self.assertEqual(token, KNOWN_TOKEN)

    def test_invalid_claims_are_refused(self):
        for kind, uid, name, ttl in (("x", "ana", "ana", 1000), ("grant", "a b", "ana", 1000), ("grant", "ana", "", 1000), ("grant", "ana", "ana", 3_600_000)):
            with self.assertRaises(ValueError):
                tokens.sign(KEY, kind, uid, name, ttl_ms=ttl)
        with self.assertRaises(ValueError):
            tokens.sign(b"short", "grant", "ana", "ana")


class ApiTests(unittest.TestCase):
    def setUp(self):
        self.directory = tempfile.TemporaryDirectory()
        self.addCleanup(self.directory.cleanup)
        root = Path(self.directory.name)
        patcher = mock.patch.dict("os.environ", {
            "NUXIVA_SOLAR_LINK_KEY": str(root / "link.key"),
            "NUXIVA_SOLAR_LINK_GRANTS": str(root / "grants.json"),
        })
        patcher.start()
        self.addCleanup(patcher.stop)
        self.user = "ana"
        self.app = FastAPI()
        self.app.include_router(api.routes)
        self.app.dependency_overrides[access.require_admin] = lambda: "admin"
        for target, value in (("access.session_user", lambda request: self.user), ("agenti.ai_studio.solar_link.api.known_user", lambda uid: uid in ("ana", "bob"))):
            started = mock.patch(target, value)
            started.start()
            self.addCleanup(started.stop)
        self.pushes = []
        pusher = mock.patch.object(client, "push", lambda kind, uid, host: self.pushes.append((kind, uid, host)) or True)
        pusher.start()
        self.addCleanup(pusher.stop)
        self.http = TestClient(self.app, base_url="https://192.168.86.142:8080")

    def test_grant_then_enter_gives_a_signed_single_user_token(self):
        self.assertEqual(self.http.put("/solar/accounts/ana").status_code, 200)
        self.assertEqual(self.pushes, [("grant", "ana", "192.168.86.142")])
        reply = self.http.post("/solar/enter", headers={"X-Nuxiva-Request": "1"})
        self.assertEqual(reply.status_code, 200)
        body = reply.json()
        self.assertEqual(body["url"], "https://192.168.86.142:8081/enter")
        claims = json.loads(bytes.fromhex(body["token"].split(".")[1]))
        self.assertEqual((claims["k"], claims["uid"]), ("enter", "ana"))
        self.assertLessEqual(claims["exp"] - claims.get("iat", claims["exp"] - 60_000), 120_000)

    def test_audit_is_relayed_for_the_administrator_only(self):
        chain = {"ok": True, "chain": {"valid": True, "entries": 1, "broken_at": None}, "entries": []}
        with mock.patch.object(client, "command", lambda kind, host, uid="admin": (200, json.dumps(chain).encode())):
            self.assertEqual(self.http.get("/solar/audit").json()["chain"]["valid"], True)
        with mock.patch.object(client, "command", lambda kind, host, uid="admin": (200, b'{"ok":true,"metrics":{}}')):
            self.assertEqual(self.http.get("/solar/metrics").json()["ok"], True)
        with mock.patch.object(client, "command", lambda kind, host, uid="admin": (0, b"")):
            self.assertEqual(self.http.get("/solar/audit").status_code, 502)
        with mock.patch.object(client, "command", lambda kind, host, uid="admin": (200, b"not json")):
            self.assertEqual(self.http.get("/solar/audit").status_code, 502)

    def test_backup_endpoints_validate_names_and_need_the_request_header(self):
        seen = []
        header = {"X-Nuxiva-Request": "1"}
        with mock.patch.object(client, "command", lambda kind, host, uid="admin": seen.append((kind, uid)) or (200, b'{"ok":true}')):
            self.assertEqual(self.http.post("/solar/backups").status_code, 403)
            self.assertEqual(self.http.post("/solar/backups", headers=header).status_code, 200)
            self.assertEqual(self.http.post("/solar/backups/b0000000001000-00/restore", headers=header).status_code, 200)
            self.assertEqual(self.http.post("/solar/backups/b0000000001000-00/verify", headers=header).status_code, 200)
            self.assertIn(self.http.post("/solar/backups/..%2Fx/restore", headers=header).status_code, (400, 404))
            self.assertEqual(self.http.post("/solar/backups/evil/verify", headers=header).status_code, 400)
        self.assertEqual(seen, [("backup", "admin"), ("restore", "b0000000001000-00"), ("verify", "b0000000001000-00")])

    def test_update_inbox_accepts_only_packages_and_reports_status(self):
        root = Path(self.directory.name) / "upd"
        header = {"X-Nuxiva-Request": "1"}
        with mock.patch.dict("os.environ", {"NUXIVA_SOLAR_UPDATE_STATE": str(root)}):
            self.assertEqual(self.http.post("/solar/update", content=b"NSRP1\nabc").status_code, 403)
            self.assertEqual(self.http.post("/solar/update", content=b"garbage", headers=header).status_code, 400)
            queued = self.http.post("/solar/update", content=b"NSRP1\nabc", headers=header)
            self.assertEqual(queued.status_code, 200)
            self.assertEqual(self.http.get("/solar/update").json()["pending"], [queued.json()["queued"]])
            for _ in range(3):
                self.http.post("/solar/update", content=b"NSRP1\nabc", headers=header)
            self.assertEqual(self.http.post("/solar/update", content=b"NSRP1\nabc", headers=header).status_code, 400)

    def test_user_cannot_enter_as_someone_else_or_without_grant(self):
        self.assertEqual(self.http.post("/solar/enter", headers={"X-Nuxiva-Request": "1"}).status_code, 403)
        self.http.put("/solar/accounts/bob")
        self.assertEqual(self.http.post("/solar/enter", headers={"X-Nuxiva-Request": "1"}).status_code, 403)
        self.assertEqual(self.http.post("/solar/enter").status_code, 403)

    def test_revoke_blocks_new_tokens_and_notifies_the_service(self):
        self.http.put("/solar/accounts/ana")
        self.assertEqual(self.http.delete("/solar/accounts/ana").status_code, 200)
        self.assertEqual(self.pushes[-1][0], "revoke")
        self.assertEqual(self.http.post("/solar/enter", headers={"X-Nuxiva-Request": "1"}).status_code, 403)

    def test_unknown_or_malformed_users_are_refused(self):
        self.assertEqual(self.http.put("/solar/accounts/ghost").status_code, 404)
        self.assertEqual(self.http.put("/solar/accounts/a%20b").status_code, 404)

    def test_unreachable_service_keeps_the_change_pending_and_retries(self):
        with mock.patch.object(client, "push", lambda *a: False):
            reply = self.http.delete("/solar/accounts/ana")
            self.http.put("/solar/accounts/bob")
        self.assertFalse(reply.json()["synced"])
        self.assertEqual(sorted(registry.pending()), [("ana", "revoke"), ("bob", "grant")])
        self.http.get("/solar/status")
        self.assertEqual(registry.pending(), [])

    def test_program_reports_manifest_state_and_version_without_actions(self):
        with mock.patch.object(program, "unit_state", lambda unit: "active"), mock.patch.object(program, "health", lambda *a: {"status": "ok", "version": "0.1.0"}):
            reply = self.http.get("/solar/program")
        body = reply.json()
        self.assertEqual(reply.status_code, 200)
        self.assertEqual((body["state"], body["reachable"], body["version"]), ("active", True, "0.1.0"))
        self.assertEqual(body["manifest"]["port"], 8081)
        self.assertEqual(body["manifest"]["protocol"], "https")
        self.assertFalse(any(body["actions"].values()))

    def test_program_survives_a_stopped_service(self):
        with mock.patch.object(program, "unit_state", lambda unit: "inactive"), mock.patch.object(program, "health", lambda *a: None):
            body = self.http.get("/solar/program").json()
        self.assertEqual((body["state"], body["reachable"], body["version"]), ("inactive", False, None))

    def test_manifest_is_https_only_and_unit_state_is_whitelisted(self):
        self.assertEqual(program.manifest()["protocol"], "https")
        done = mock.Mock(stdout="weird\n")
        with mock.patch.object(program.subprocess, "run", return_value=done):
            self.assertEqual(program.unit_state("x.service"), "unknown")
        with mock.patch.object(program.subprocess, "run", side_effect=OSError):
            self.assertEqual(program.unit_state("x.service"), "unknown")

    def test_status_requires_a_session(self):
        self.user = None
        self.assertEqual(self.http.get("/solar/status").status_code, 401)

    @unittest.skipIf(os.name == "nt", "permessi POSIX")
    def test_key_is_created_once_with_restricted_mode(self):
        first = keyfile.load_key()
        self.assertEqual(first, keyfile.load_key())
        self.assertEqual(len(first), 32)
        self.assertEqual(keyfile.key_path().stat().st_mode & 0o007, 0)


KNOWN_TOKEN = "v1.7b22617564223a22736f6c6172222c22657870223a36313030302c226b223a226772616e74222c226e223a223030313132323333343435353636373738383939616162626363646465656666222c226e616d65223a22616e61222c22756964223a22616e61227d.6449d6c2594b1976452b69de0462ed448b14f1a69125e2c3d57125f35807f9e0"

if __name__ == "__main__":
    unittest.main()
