import hashlib
import json
import unittest
from unittest import mock

import httpx

from tests.anatomy_support import SLOT, WorkspaceCase

import nxpkg
import nxpkg_trust
from agenti.store import repositories
from agenti.store import repository_index as ri
from agenti.store import safe_fetch
from agenti.store.service import store_service


def public(host, port):
    return ["93.184.216.34"]


def private(host, port):
    return ["10.0.0.7"]


def handler_for(routes):
    def handle(request: httpx.Request) -> httpx.Response:
        entry = routes.get(str(request.url))
        if entry is None:
            return httpx.Response(404)
        return entry(request) if callable(entry) else entry
    return handle


class SafeFetchTests(unittest.IsolatedAsyncioTestCase):
    async def fetch(self, routes, url="https://repo.example.org/index.json", limit=1000, resolver=public):
        transport = httpx.MockTransport(handler_for(routes))
        return await safe_fetch.fetch_bytes(url, limit, resolver=resolver, transport=transport)

    async def test_returns_body_and_enforces_limits(self):
        self.assertEqual(await self.fetch({"https://repo.example.org/index.json": httpx.Response(200, content=b"ok")}), b"ok")
        with self.assertRaises(safe_fetch.FetchError) as ctx:
            await self.fetch({"https://repo.example.org/index.json": httpx.Response(200, content=b"x" * 2000)})
        self.assertEqual(str(ctx.exception), "response_too_large")
        with self.assertRaises(safe_fetch.FetchError):
            await self.fetch({})

    async def test_redirects_are_revalidated(self):
        ok = {
            "https://repo.example.org/index.json": httpx.Response(302, headers={"location": "https://cdn.example.org/real.json"}),
            "https://cdn.example.org/real.json": httpx.Response(200, content=b"real"),
        }
        self.assertEqual(await self.fetch(ok), b"real")
        for target in ("http://cdn.example.org/real.json", "https://127.0.0.1/x", "https://localhost/x", "file:///etc/passwd"):
            bad = {"https://repo.example.org/index.json": httpx.Response(302, headers={"location": target})}
            with self.assertRaises(safe_fetch.FetchError, msg=target):
                await self.fetch(bad)
        loop = {"https://repo.example.org/index.json": httpx.Response(302, headers={"location": "https://repo.example.org/index.json"})}
        with self.assertRaises(safe_fetch.FetchError) as ctx:
            await self.fetch(loop)
        self.assertEqual(str(ctx.exception), "too_many_redirects")

    async def test_private_resolution_is_refused(self):
        with self.assertRaises(safe_fetch.FetchError) as ctx:
            await self.fetch({"https://repo.example.org/index.json": httpx.Response(200, content=b"x")}, resolver=private)
        self.assertIn("unsafe_url", str(ctx.exception))


class IndexSignatureTests(unittest.TestCase):
    def payload(self, sequence=1):
        return {"schema": 1, "sequence": sequence, "packages": []}

    def test_trusted_untrusted_unsigned_and_tampered(self):
        priv, pub = nxpkg.generate_keypair()
        other_priv, other_pub = nxpkg.generate_keypair()
        doc = ri.sign_index(self.payload(), priv)
        raw = json.dumps(doc).encode()
        self.assertEqual(ri.verify_index(ri.parse_index(raw), [pub])["trust"], "trusted")
        self.assertEqual(ri.verify_index(ri.parse_index(raw), [other_pub])["trust"], "untrusted")
        self.assertEqual(ri.verify_index(ri.parse_index(json.dumps({"payload": self.payload()}).encode()), [pub])["trust"], "unsigned")
        doc["payload"]["sequence"] = 99
        with self.assertRaises(ri.IndexInvalid):
            ri.verify_index(ri.parse_index(json.dumps(doc).encode()), [pub])

    def test_malformed_documents_are_rejected(self):
        for raw in (b"not json", b"[]", b'{"payload": 1}', b'{"payload": {"schema": 2, "sequence": 1, "packages": []}}',
                    b'{"payload": {"schema": 1, "sequence": 0, "packages": []}}', b'{"payload": {"schema": 1, "sequence": true, "packages": []}}',
                    b'{"payload": {"schema": 1, "sequence": 1, "packages": "x"}}', b"x" * (ri.MAX_INDEX_BYTES + 1)):
            with self.assertRaises(ri.IndexInvalid, msg=raw[:40]):
                ri.parse_index(raw)


class IndexCliTests(WorkspaceCase):
    def test_cli_signs_an_index_that_verifies(self):
        import nuxiva_algo
        priv, pub = nxpkg.generate_keypair()
        key_file = self.base / "key.pem"
        key_file.write_bytes(priv)
        index_file = self.base / "index.json"
        index_file.write_text(json.dumps({"schema": 1, "sequence": 1, "packages": []}), encoding="utf-8")
        self.assertEqual(nuxiva_algo.main(["index-sign", str(index_file), "--key", str(key_file)]), 0)
        signed = (self.base / "index.signed.json").read_bytes()
        self.assertEqual(ri.verify_index(ri.parse_index(signed), [pub])["trust"], "trusted")


class RepositoryFlowTests(WorkspaceCase, unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        patches = [
            mock.patch.object(repositories, "STATE_DIR", self.base),
            mock.patch.object(repositories, "REPOS_FILE", self.base / "repos.json"),
            mock.patch.object(repositories, "INSTALLED_CUSTOM_FILE", self.base / "installed.json"),
            mock.patch("agenti.store.netguard._system_resolver", public),
        ]
        for patcher in patches:
            patcher.start()
            self.addCleanup(patcher.stop)
        self.priv, self.pub = nxpkg.generate_keypair()
        nxpkg_trust.add_signer(self.pub)
        repositories.add_repository("Lab", "https://repo.example.org/index.json")
        self.repo_id = repositories.load_repositories()[1]["id"]

    def serve(self, payload, key):
        raw = json.dumps(ri.sign_index(payload, key) if key else {"payload": payload}).encode()
        return httpx.MockTransport(handler_for({"https://repo.example.org/index.json": httpx.Response(200, content=raw)}))

    def package(self, **extra):
        return {"id": "anpr_x", "title": "ANPR X", "category": "vision", "size_gb": 0.1, "slot": SLOT, "version": "1.0.0", **extra}

    async def test_refresh_sets_trust_and_enforces_sequence(self):
        payload = {"schema": 1, "sequence": 5, "packages": [self.package(), self.package(id="needs_hash", install_url="https://cdn.example.org/a.nxpkg")]}
        repo = await repositories.refresh_repository(self.repo_id, transport=self.serve(payload, self.priv))
        self.assertEqual(repo["trust"], "trusted")
        self.assertEqual(repo["sequence"], 5)
        self.assertEqual([p["raw_id"] for p in repo["packages"]], ["anpr_x"])

        old = {**payload, "sequence": 4}
        with self.assertRaises(ValueError) as ctx:
            await repositories.refresh_repository(self.repo_id, transport=self.serve(old, self.priv))
        self.assertEqual(str(ctx.exception), "index_rollback_rejected")

        _, intruder = nxpkg.generate_keypair()
        intruder_priv, _ = nxpkg.generate_keypair()
        with self.assertRaises(ValueError) as ctx:
            await repositories.refresh_repository(self.repo_id, transport=self.serve({**payload, "sequence": 6}, intruder_priv))
        self.assertEqual(str(ctx.exception), "index_signer_changed")

    async def test_unsigned_and_untrusted_indexes_are_labelled(self):
        payload = {"schema": 1, "sequence": 1, "packages": [self.package()]}
        repo = await repositories.refresh_repository(self.repo_id, transport=self.serve(payload, None))
        self.assertEqual(repo["trust"], "unsigned")
        self.assertEqual(repositories.repository_trust(self.repo_id), "unsigned")

    async def test_install_from_signed_index_pins_hash_and_gates_risk(self):
        directory = self.make_algo("algo_from_repo", code="def run(p):\n    return {'gesture': 'repo'}\n", version="1.0.0")
        archive = self.pack(directory, "from_repo").read_bytes()
        digest = hashlib.sha256(archive).hexdigest()
        package = self.package(id="algo_from_repo", algorithm_id="algo_from_repo", install_url="https://cdn.example.org/a.nxpkg", checksum=digest)
        payload = {"schema": 1, "sequence": 1, "packages": [package]}
        item_id = f"{self.repo_id}:algo_from_repo"

        async def fake_fetch(url, limit, **kwargs):
            return archive

        with mock.patch("agenti.store.service.psutil") as ps, mock.patch("agenti.store.safe_fetch.fetch_bytes", fake_fetch):
            ps.disk_usage.return_value = mock.Mock(free=500 * 1024**3)
            ps.virtual_memory.return_value = mock.Mock(total=16 * 1024**3)

            await repositories.refresh_repository(self.repo_id, transport=self.serve(payload, None))
            blocked = await store_service.install_package(item_id, "admin")
            self.assertEqual(blocked["error"], "risk_confirmation_required")
            self.assertFalse((self.user_dir / "senses").exists())

            await repositories.refresh_repository(self.repo_id, transport=self.serve({**payload, "sequence": 2}, self.priv))
            done = await store_service.install_package(item_id, "admin")
            self.assertTrue(done["ok"], done)
            self.assertTrue(any(self.user_dir.rglob("algo_from_repo/manifest.toml")))

            tampered = {**package, "checksum": "0" * 64}
            await repositories.refresh_repository(self.repo_id, transport=self.serve({**payload, "sequence": 3, "packages": [tampered]}, self.priv))
            bad = await store_service.install_package(item_id, "admin")
            self.assertEqual(bad["error"], "checksum_mismatch")

            wrong_slot = {**package, "slot": "senses.vision.other"}
            await repositories.refresh_repository(self.repo_id, transport=self.serve({**payload, "sequence": 4, "packages": [wrong_slot]}, self.priv))
            mismatch = await store_service.install_package(item_id, "admin")
            self.assertEqual(mismatch["error"], "slot_mismatch")


if __name__ == "__main__":
    unittest.main()
