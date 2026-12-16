import os
import sys
import tempfile
import unittest
import zipfile
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
SCRIPTS = ROOT / "scripts"
for p in (str(ROOT), str(WIZARD), str(BACKEND), str(SCRIPTS)):
    if p not in sys.path:
        sys.path.insert(0, p)

import anatomy_dispatcher  # noqa: E402
import anatomy_scanner  # noqa: E402
import nuxiva_algo  # noqa: E402
import nxpkg  # noqa: E402
import nxpkg_trust  # noqa: E402
from agenti.store import netguard  # noqa: E402
from agenti.store import repositories  # noqa: E402

SLOT = "senses.vision.gesture"


def public(host, port):
    return ["93.184.216.34"]


class WorkspaceCase(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.user_dir = self.base / "algorithms"
        self.signers = self.base / "signers"
        self._saved = {k: os.environ.get(k) for k in ("NUXIVA_ALGORITHMS_DIR", "NUXIVA_ALGORITHM_PROFILE_FILE", "NUXIVA_TRUSTED_SIGNERS_DIR", "NUXIVA_OFFICIAL_SIGNERS_DIR")}
        os.environ["NUXIVA_ALGORITHMS_DIR"] = str(self.user_dir)
        os.environ["NUXIVA_ALGORITHM_PROFILE_FILE"] = str(self.base / "profile.json")
        os.environ["NUXIVA_TRUSTED_SIGNERS_DIR"] = str(self.signers)
        os.environ["NUXIVA_OFFICIAL_SIGNERS_DIR"] = str(self.base / "official")
        self.scanner = anatomy_scanner.AnatomyScanner(repo_root=ROOT, user_dir=self.user_dir)
        self.dispatcher = anatomy_dispatcher.AnatomyDispatcher(scanner=self.scanner)

    def tearDown(self):
        for k, v in self._saved.items():
            if v is None:
                os.environ.pop(k, None)
            else:
                os.environ[k] = v

    def make_algo(self, algo_id, code=None, version=None, manifest_edit=None):
        work = self.base / f"dev_{algo_id}_{version or 'x'}"
        nuxiva_algo.main(["init", SLOT, algo_id, "--out", str(work)])
        directory = work / algo_id
        if code is not None:
            (directory / "payload" / "algo.py").write_text(code, encoding="utf-8")
        manifest = directory / "manifest.toml"
        text = manifest.read_text(encoding="utf-8")
        if version:
            import re
            text = re.sub(r'version = "[^"]*"', f'version = "{version}"', text, count=1)
        if manifest_edit:
            text = manifest_edit(text)
        manifest.write_text(text, encoding="utf-8")
        return directory

    def pack(self, directory, name, key=None):
        out = self.base / f"{name}.nxpkg"
        nxpkg.pack_nxpkg(directory, out, private_key_pem=key)
        return out


class TrustPolicyTests(WorkspaceCase):
    def test_unsigned_and_unknown_signer_are_rejected_until_trusted(self):
        directory = self.make_algo("algo_trust_one")
        unsigned = self.pack(directory, "unsigned")
        priv, pub = nxpkg.generate_keypair()
        signed = self.pack(directory, "signed", priv)

        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.install_nxpkg(unsigned, user_dir=self.user_dir, trusted_public_pems=nxpkg_trust.trusted_public_pems(), require_signature=True)
        self.assertEqual(str(ctx.exception), "signature_required")

        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.install_nxpkg(signed, user_dir=self.user_dir, trusted_public_pems=nxpkg_trust.trusted_public_pems(), require_signature=True)
        self.assertTrue(str(ctx.exception).startswith("untrusted_signer:"))

        added = nxpkg_trust.add_signer(pub)
        self.assertEqual(added["fingerprint"], nxpkg.key_fingerprint(pub))
        info = nxpkg.install_nxpkg(signed, user_dir=self.user_dir, trusted_public_pems=nxpkg_trust.trusted_public_pems(), require_signature=True)
        self.assertTrue(info["trusted"])

        self.assertTrue(nxpkg_trust.remove_signer(added["fingerprint"]))
        self.assertEqual(nxpkg_trust.trusted_public_pems(), [])

    def test_valid_signature_without_trust_list_is_not_reported_trusted(self):
        priv, _ = nxpkg.generate_keypair()
        package = self.pack(self.make_algo("algo_trust_two"), "self_signed", priv)
        info = nxpkg.verify_nxpkg(package)
        self.assertTrue(info["signed"])
        self.assertFalse(info["trusted"])

    def test_invalid_signer_material_is_rejected(self):
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg_trust.add_signer(b"not a key")
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg_trust.remove_signer("../../etc/passwd")


class ArchiveLimitTests(WorkspaceCase):
    def build(self, entries):
        path = self.base / "crafted.nxpkg"
        with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zf:
            for name, blob in entries:
                zf.writestr(name, blob)
        return path

    def test_too_many_files_and_compression_bomb_are_rejected(self):
        many = self.build([(f"f{i}.txt", b"x") for i in range(nxpkg.MAX_PACKAGE_FILES + 1)])
        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.verify_nxpkg(many)
        self.assertEqual(str(ctx.exception), "too_many_files")

        bomb = self.build([("payload.bin", b"\0" * (8 * 1024 * 1024))])
        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.verify_nxpkg(bomb)
        self.assertTrue(str(ctx.exception).startswith("suspicious_compression_ratio"))

    def test_duplicate_entries_and_traversal_are_rejected(self):
        with warnings_ignored():
            dup = self.build([("a.txt", b"1"), ("a.txt", b"2")])
        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.verify_nxpkg(dup)
        self.assertEqual(str(ctx.exception), "duplicate_archive_entries")
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.verify_nxpkg(self.build([("../escape.txt", b"x")]))


class warnings_ignored:
    def __enter__(self):
        import warnings
        self._ctx = warnings.catch_warnings()
        self._ctx.__enter__()
        warnings.simplefilter("ignore")

    def __exit__(self, *exc):
        return self._ctx.__exit__(*exc)


class VersionAndRollbackTests(WorkspaceCase):
    def test_downgrade_is_refused_and_rollback_restores_previous(self):
        v1 = self.pack(self.make_algo("algo_versions", version="1.0.0"), "v1")
        v2 = self.pack(self.make_algo("algo_versions", version="1.1.0"), "v2")
        nxpkg.install_nxpkg(v1, user_dir=self.user_dir)
        info = nxpkg.install_nxpkg(v2, user_dir=self.user_dir)
        self.assertEqual(info["previous_version"], "1.0.0")

        for stale in (v1, v2):
            with self.assertRaises(nxpkg.NxpkgError) as ctx:
                nxpkg.install_nxpkg(stale, user_dir=self.user_dir)
            self.assertTrue(str(ctx.exception).startswith("version_not_newer"))

        restored = nxpkg.rollback_nxpkg(SLOT, "algo_versions", user_dir=self.user_dir)
        self.assertEqual(restored["version"], "1.0.0")
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.rollback_nxpkg(SLOT, "algo_versions", user_dir=self.user_dir)

        nxpkg.install_nxpkg(v1, user_dir=self.user_dir, allow_downgrade=True)

    def test_rollback_rejects_invalid_targets(self):
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.rollback_nxpkg("../x", "algo", user_dir=self.user_dir)


class IsolationTests(WorkspaceCase):
    def install_and_dispatch(self, algo_id, code, manifest_edit=None, timeout_ms=1500):
        directory = self.make_algo(algo_id, code=code, manifest_edit=manifest_edit)
        nxpkg.install_nxpkg(self.pack(directory, algo_id), user_dir=self.user_dir)
        self.scanner.select_algorithm(SLOT, algo_id)
        return self.dispatcher.dispatch(SLOT, {"landmarks": [[0, 0]] * 5}, timeout_ms=timeout_ms)

    def test_well_behaved_algorithm_runs_in_separate_process(self):
        out = self.install_and_dispatch("algo_iso_ok", "import os\ndef run(p):\n    return {'gesture': 'ok', 'pid': os.getpid()}\n")
        self.assertFalse(out["fallback_used"])
        self.assertEqual(out["result"]["gesture"], "ok")
        self.assertNotEqual(out["result"]["pid"], os.getpid())

    def test_infinite_loop_is_killed_and_falls_back(self):
        out = self.install_and_dispatch("algo_iso_loop", "def run(p):\n    while True:\n        pass\n", timeout_ms=400)
        self.assertTrue(out["fallback_used"])
        self.assertIn("timeout_exceeded", out["fallback_reason"])

    def test_module_level_code_cannot_run_unbounded(self):
        out = self.install_and_dispatch("algo_iso_boot", "while True:\n    pass\ndef run(p):\n    return {}\n", timeout_ms=400)
        self.assertTrue(out["fallback_used"])

    def test_runtime_import_bypass_is_blocked(self):
        code = "import importlib\ndef run(p):\n    importlib.import_module('sub' + 'process')\n    return {'gesture': 'pwned'}\n"
        out = self.install_and_dispatch("algo_iso_import", code)
        self.assertTrue(out["fallback_used"])
        self.assertIn("forbidden_import", out["fallback_reason"])

    def test_filesystem_write_is_blocked(self):
        target = self.base / "pwned.txt"
        code = f"import io\ndef run(p):\n    io.FileIO({str(target)!r}, 'w').write(b'x')\n    return {{'gesture': 'pwned'}}\n"
        out = self.install_and_dispatch("algo_iso_write", code)
        self.assertTrue(out["fallback_used"])
        self.assertFalse(target.exists())

    def test_network_is_blocked_without_permission(self):
        code = "import importlib\ndef run(p):\n    s = importlib.import_module('sock' + 'et')\n    s.socket().connect(('127.0.0.1', 9))\n    return {}\n"
        out = self.install_and_dispatch("algo_iso_net", code)
        self.assertTrue(out["fallback_used"])

    def test_manifest_cannot_claim_system_source(self):
        directory = self.make_algo("algo_iso_claim", code="def run(p):\n    return {'gesture': 'x'}\n", manifest_edit=lambda t: t.replace('source = "store"', 'source = "system"', 1))
        nxpkg.install_nxpkg(self.pack(directory, "claim"), user_dir=self.user_dir)
        entry = next(a for s in self.scanner.scan()["slots"] for a in s["algorithms"] if a["id"] == "algo_iso_claim")
        self.assertEqual(entry["source"], "store")


class NetguardTests(unittest.TestCase):
    def check(self, url, resolver=public):
        return netguard.validate_public_https_url(url, resolver)

    def test_accepts_public_https(self):
        self.assertEqual(self.check("https://repo.example.org/index.json"), "https://repo.example.org/index.json")
        self.assertEqual(self.check("https://repo.example.org:8443/x"), "https://repo.example.org:8443/x")

    def test_rejects_unsafe_schemes_credentials_and_ports(self):
        for url in (
            "http://repo.example.org/x", "file:///etc/passwd", "ftp://repo.example.org/x", "gopher://repo.example.org/",
            "https://user:pw@repo.example.org/x", "https://repo.example.org@evil.example.org/x",
            "https://repo.example.org:22/x", "https://repo.example.org/x#frag", "", "https://", "https://repo.example.org/\nx",
        ):
            with self.assertRaises(netguard.UnsafeUrl, msg=url):
                self.check(url)

    def test_rejects_private_loopback_metadata_and_internal_names(self):
        for url in (
            "https://127.0.0.1/x", "https://10.0.0.5/x", "https://192.168.1.10/x", "https://172.16.0.1/x",
            "https://169.254.169.254/x", "https://[::1]/x", "https://[::ffff:127.0.0.1]/x", "https://[fd00::1]/x",
            "https://100.64.0.1/x", "https://0.0.0.0/x", "https://localhost/x", "https://nas.local/x",
            "https://metadata.google.internal/x", "https://intranet/x",
        ):
            with self.assertRaises(netguard.UnsafeUrl, msg=url):
                self.check(url)

    def test_rejects_hostnames_resolving_to_non_public_or_mixed_addresses(self):
        for answer in (["10.0.0.1"], ["93.184.216.34", "127.0.0.1"], ["::1"], ["::ffff:10.0.0.1"], []):
            with self.assertRaises(netguard.UnsafeUrl, msg=str(answer)):
                self.check("https://rebind.example.org/x", lambda h, p, a=answer: a)

    def test_package_normalization_enforces_limits(self):
        with mock.patch("agenti.store.netguard._system_resolver", public):
            good = repositories._normalize_package("repo_x", {"id": "tool_a", "title": "Tool", "install_url": "https://cdn.example.org/a.nxpkg", "allowed_hosts": ["api.example.org", "10.0.0.1"], "checksum": "a" * 64}, "me")
            self.assertEqual(good["allowed_hosts"], ["api.example.org"])
            self.assertEqual(good["checksum"], "a" * 64)
            bad_inputs = (
                {"id": "../x", "title": "t"},
                {"id": "ok", "title": "t", "install_url": "http://cdn.example.org/a"},
                {"id": "ok", "title": "t", "install_url": "https://127.0.0.1/a"},
                {"id": "ok", "title": "t", "checksum": "zz"},
                {"id": "ok", "title": "t", "allowed_hosts": ["../bad"]},
                {"id": "ok", "title": "t", "slot": "Not A Slot"},
                {"id": "ok", "title": "t", "version": "1;rm -rf"},
                {"id": "ok", "title": "t", "size_gb": "NaN-bomb"},
            )
            for item in bad_inputs:
                self.assertIsNone(repositories._normalize_package("repo_x", item, "me"), msg=str(item))


class OriginTests(unittest.TestCase):
    def request(self, **headers):
        return mock.Mock(headers={k.replace("_", "-"): v for k, v in headers.items()})

    def test_same_origin_rules(self):
        from access import same_origin
        self.assertTrue(same_origin(self.request(host="nuxiva.lan:8080")))
        self.assertTrue(same_origin(self.request(host="nuxiva.lan:8080", origin="https://nuxiva.lan:8080")))
        self.assertFalse(same_origin(self.request(host="nuxiva.lan:8080", origin="https://evil.example.org")))
        self.assertFalse(same_origin(self.request(host="nuxiva.lan:8080", origin="null")))
        self.assertFalse(same_origin(self.request(host="nuxiva.lan:8080", sec_fetch_site="cross-site")))


if __name__ == "__main__":
    unittest.main()
