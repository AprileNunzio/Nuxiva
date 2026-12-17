import io
import os
import unittest
from unittest import mock

from fastapi.testclient import TestClient

from tests.anatomy_support import SLOT, WorkspaceCase

import anatomy_api
import nxpkg
import nuxiva_supervisor
from access import require_admin
from tests.test_provider_config import CODE, CONFIG

HEADERS = {"X-Nuxiva-Request": "1"}


class ProviderApiTests(WorkspaceCase):
    def setUp(self):
        super().setUp()
        self._vault_env = os.environ.get("NUXIVA_PROVIDER_VAULT_DIR")
        os.environ["NUXIVA_PROVIDER_VAULT_DIR"] = str(self.base / "vault")
        directory = self.make_algo("algo_api_cfg", code=CODE, manifest_edit=lambda t: t + "\n" + CONFIG)
        nxpkg.install_nxpkg(self.pack(directory, "algo_api_cfg"), user_dir=self.user_dir)
        patches = [
            mock.patch.object(anatomy_api, "scanner", self.scanner),
            mock.patch.object(anatomy_api, "dispatcher", self.dispatcher),
            mock.patch.object(anatomy_api.mesh_ledger, "append_state_change"),
            mock.patch.object(anatomy_api.store, "event"),
            mock.patch.object(anatomy_api.auth, "authenticate", lambda user, password, ip: password == "correct-password"),
        ]
        for patcher in patches:
            patcher.start()
            self.addCleanup(patcher.stop)
        nuxiva_supervisor.admin.dependency_overrides[require_admin] = lambda: "test_admin"
        self.addCleanup(nuxiva_supervisor.admin.dependency_overrides.pop, require_admin, None)
        self.client = TestClient(nuxiva_supervisor.admin)

    def tearDown(self):
        if self._vault_env is None:
            os.environ.pop("NUXIVA_PROVIDER_VAULT_DIR", None)
        else:
            os.environ["NUXIVA_PROVIDER_VAULT_DIR"] = self._vault_env
        super().tearDown()

    def test_chain_endpoint_validates_and_applies(self):
        ok = self.client.put("/api/anatomy/algorithms/chain", headers=HEADERS, json={"slot": SLOT, "fallbacks": ["algo_api_cfg"]})
        self.assertEqual(ok.status_code, 200)
        slot = next(s for s in ok.json()["slots"] if s["slot"] == SLOT)
        self.assertEqual(slot["fallback_chain"], ["algo_api_cfg"])
        self.assertEqual(self.client.put("/api/anatomy/algorithms/chain", headers=HEADERS, json={"slot": SLOT, "fallbacks": ["ghost"]}).status_code, 400)
        self.assertEqual(self.client.put("/api/anatomy/algorithms/chain", headers=HEADERS, json={"slot": "x.y", "fallbacks": []}).status_code, 404)
        self.assertEqual(self.client.put("/api/anatomy/algorithms/chain", headers=HEADERS, json=[]).status_code, 400)

    def test_params_endpoint(self):
        body = {"slot": SLOT, "algorithm_id": "algo_api_cfg", "params": {"threshold": 0.9}}
        self.assertEqual(self.client.put("/api/anatomy/providers/params", headers=HEADERS, json=body).status_code, 200)
        body["params"] = {"threshold": 7}
        self.assertEqual(self.client.put("/api/anatomy/providers/params", headers=HEADERS, json=body).status_code, 400)
        body["algorithm_id"] = "ghost"
        self.assertEqual(self.client.put("/api/anatomy/providers/params", headers=HEADERS, json=body).status_code, 404)

    def test_secret_endpoint_requires_password_and_never_returns_value(self):
        body = {"slot": SLOT, "algorithm_id": "algo_api_cfg", "name": "api_key", "value": "sk-very-secret-value", "password": "wrong"}
        self.assertEqual(self.client.put("/api/anatomy/providers/secret", headers=HEADERS, json=body).status_code, 403)
        body["password"] = "correct-password"
        saved = self.client.put("/api/anatomy/providers/secret", headers=HEADERS, json=body)
        self.assertEqual(saved.status_code, 200)
        self.assertEqual(saved.json(), {"secrets_set": ["api_key"]})
        listing = self.client.get("/api/anatomy/providers")
        self.assertEqual(listing.json()["secrets_set"][f"{SLOT}/algo_api_cfg"], ["api_key"])
        self.assertNotIn("sk-very-secret-value", listing.text)
        self.assertEqual(self.client.put("/api/anatomy/providers/secret", headers=HEADERS, json={**body, "name": "other"}).status_code, 400)
        removed = self.client.put("/api/anatomy/providers/secret", headers=HEADERS, json={**body, "delete": True})
        self.assertEqual(removed.json(), {"secrets_set": []})
        self.assertEqual(self.client.put("/api/anatomy/providers/secret", headers=HEADERS, json={**body, "delete": True}).status_code, 404)

    def test_network_endpoint_approves_only_declared_hosts(self):
        directory = self.make_algo("algo_api_net", code=CODE, manifest_edit=lambda t: t.replace("network = false", 'network = true\nhosts = ["api.example.org"]', 1))
        nxpkg.install_nxpkg(self.pack(directory, "algo_api_net"), user_dir=self.user_dir)
        os.environ["NUXIVA_EGRESS_FILE"] = str(self.base / "egress.json")
        self.addCleanup(os.environ.pop, "NUXIVA_EGRESS_FILE", None)
        listing = self.client.get("/api/anatomy/providers").json()
        self.assertEqual(listing["network"][f"{SLOT}/algo_api_net"], {"declared": ["api.example.org"], "approved": []})
        body = {"slot": SLOT, "algorithm_id": "algo_api_net", "hosts": ["api.example.org"], "password": "wrong"}
        self.assertEqual(self.client.put("/api/anatomy/providers/network", headers=HEADERS, json=body).status_code, 403)
        body["password"] = "correct-password"
        self.assertEqual(self.client.put("/api/anatomy/providers/network", headers=HEADERS, json=body).json()["approved"], ["api.example.org"])
        self.assertEqual(self.client.put("/api/anatomy/providers/network", headers=HEADERS, json={**body, "hosts": ["evil.example.org"]}).status_code, 400)

    def test_install_endpoint_requires_password_and_trusted_signature(self):
        priv, pub = nxpkg.generate_keypair()
        directory = self.make_algo("algo_api_new", code=CODE)
        signed = self.pack(directory, "api_signed", priv).read_bytes()
        unsigned = self.pack(directory, "api_unsigned").read_bytes()

        def post(blob, **form):
            return self.client.post("/api/anatomy/algorithms/install", headers=HEADERS, files={"file": ("p.nxpkg", io.BytesIO(blob))}, data=form)

        self.assertEqual(post(signed, password="wrong").status_code, 403)
        self.assertEqual(post(signed, password="correct-password").json()["detail"].split(":")[0], "untrusted_signer")
        self.assertEqual(post(unsigned, password="correct-password").json()["detail"], "signature_required")
        self.assertEqual(post(unsigned, password="correct-password", allow_untrusted="yes").status_code, 400)

        from nxpkg_trust import add_signer
        add_signer(pub)
        done = post(signed, password="correct-password")
        self.assertEqual(done.status_code, 200)
        self.assertTrue(done.json()["installed"]["trusted"])

        directory2 = self.make_algo("algo_api_other", code=CODE)
        forced = post(self.pack(directory2, "api_other").read_bytes(), password="correct-password", allow_untrusted="INSTALL UNTRUSTED")
        self.assertEqual(forced.status_code, 200)
        self.assertFalse(forced.json()["installed"]["trusted"])


if __name__ == "__main__":
    unittest.main()
