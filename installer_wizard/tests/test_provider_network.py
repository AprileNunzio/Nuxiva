import os
import unittest
from unittest import mock

from tests.anatomy_support import SLOT, WorkspaceCase

import anatomy_dispatcher
import nxpkg
from agenti.store import egress


def public(host, port):
    return ["93.184.216.34"]


CODE = """import socket

def run(p):
    out = {}
    for label, action in (
        ("other_host", lambda: socket.getaddrinfo("other.example.org", 443)),
        ("declared_host", lambda: socket.getaddrinfo("api.example.org", 443)),
        ("loopback", lambda: socket.create_connection(("127.0.0.1", 443), timeout=0.2)),
        ("plain_port", lambda: socket.create_connection(("93.184.216.34", 80), timeout=0.2)),
    ):
        try:
            action()
            out[label] = "ok"
        except PermissionError as exc:
            out[label] = "blocked:" + str(exc)
        except OSError:
            out[label] = "os_error"
    return {"gesture": "net", "net": out}
"""


def with_network(text):
    return text.replace("network = false", 'network = true\nhosts = ["api.example.org"]', 1)


class EgressStateTests(WorkspaceCase):
    def setUp(self):
        super().setUp()
        self._old = os.environ.get("NUXIVA_EGRESS_FILE")
        os.environ["NUXIVA_EGRESS_FILE"] = str(self.base / "egress.json")

    def tearDown(self):
        if self._old is None:
            os.environ.pop("NUXIVA_EGRESS_FILE", None)
        else:
            os.environ["NUXIVA_EGRESS_FILE"] = self._old
        super().tearDown()

    def test_approvals_are_limited_to_declared_hosts(self):
        declared = ["api.example.org", "cdn.example.org"]
        self.assertEqual(egress.approved_hosts("o", declared), [])
        self.assertEqual(egress.set_approved("o", declared, ["api.example.org"]), ["api.example.org"])
        self.assertEqual(egress.approved_hosts("o", declared), ["api.example.org"])
        self.assertEqual(egress.approved_hosts("o", ["cdn.example.org"]), [])
        with self.assertRaises(ValueError):
            egress.set_approved("o", declared, ["evil.example.org"])
        self.assertEqual(egress.clean_hosts(["API.example.org", "10.0.0.1", "a:b", "x", "api.example.org"]), ["api.example.org"])
        self.assertEqual(egress.set_approved("o", declared, []), [])
        self.assertEqual((self.base / "egress.json").stat().st_mode & 0o777, 0o600)

    def test_resolution_drops_private_answers(self):
        egress.set_approved("o", ["api.example.org"], ["api.example.org"])
        self.assertEqual(egress.resolve_allowed("o", ["api.example.org"], lambda h, p: ["93.184.216.34"]), {"api.example.org": ["93.184.216.34"]})
        self.assertEqual(egress.resolve_allowed("o", ["api.example.org"], lambda h, p: ["10.0.0.5"]), {})
        self.assertEqual(egress.resolve_allowed("o", ["api.example.org"], lambda h, p: ["10.0.0.5", "93.184.216.34"]), {})


class NetworkEnforcementTests(EgressStateTests):
    def install(self):
        directory = self.make_algo("algo_net", code=CODE, manifest_edit=with_network)
        nxpkg.install_nxpkg(self.pack(directory, "algo_net"), user_dir=self.user_dir)
        self.scanner.select_algorithm(SLOT, "algo_net")

    def run_algo(self):
        anatomy_dispatcher._HOST_CACHE.clear()
        with mock.patch("agenti.store.netguard._system_resolver", public):
            return self.dispatcher.dispatch(SLOT, {}, timeout_ms=4000)

    def test_network_package_must_declare_hosts(self):
        directory = self.make_algo("algo_net_nohosts", manifest_edit=lambda t: t.replace("network = false", "network = true", 1))
        with self.assertRaises(nxpkg.NxpkgError) as ctx:
            nxpkg.pack_nxpkg(directory, self.base / "x.nxpkg")
        self.assertEqual(str(ctx.exception), "network_requires_hosts")
        with self.assertRaises(nxpkg.NxpkgError):
            nxpkg.validate_permissions(SLOT, {"network": True, "hosts": ["10.0.0.1"]})

    def test_declared_but_unapproved_host_gets_no_network(self):
        self.install()
        out = self.run_algo()
        self.assertTrue(out["fallback_used"])
        self.assertIn("forbidden_import", out["fallback_reason"])

    def test_approved_host_is_the_only_reachable_destination(self):
        self.install()
        egress.set_approved(f"{SLOT}/algo_net", ["api.example.org"], ["api.example.org"])
        out = self.run_algo()
        self.assertFalse(out["fallback_used"], out)
        net = out["result"]["net"]
        self.assertTrue(net["other_host"].startswith("blocked"))
        self.assertTrue(net["loopback"].startswith("blocked"))
        self.assertTrue(net["plain_port"].startswith("blocked"))
        self.assertNotIn("blocked", net["declared_host"])


if __name__ == "__main__":
    unittest.main()
