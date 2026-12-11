import asyncio
import os
import socket
import subprocess
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from access import require_admin
from agenti.firewall import dns_api, dns_shield as shield

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-dns"
HEADERS = {"X-Nuxiva-Request": "1"}


class Sandbox(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        for target, value in (("CONFIG_FILE", self.tmp / "dns.json"), ("ETC_DIR", self.tmp), ("STATE", self.tmp / "state"),
                              ("LISTS", self.tmp / "state" / "lists")):
            patcher = mock.patch.object(shield, target, value)
            patcher.start()
            self.addCleanup(patcher.stop)


class ConfigTests(Sandbox):
    def test_defaults_and_partial_updates(self):
        self.assertEqual(shield.read_config()["mode"], "nxdomain")
        data = shield.update_config({"mode": "sinkhole", "deny": ["Ads.Example.com."], "clients": ["192.168.1.7/24"]})
        self.assertEqual((data["mode"], data["deny"], data["clients"]), ("sinkhole", ["ads.example.com"], ["192.168.1.0/24"]))
        self.assertEqual(shield.read_config()["deny"], ["ads.example.com"])
        self.assertEqual(oct(shield.CONFIG_FILE.stat().st_mode & 0o777), "0o644")

    def test_hostile_values_are_rejected(self):
        for bad in ({"mode": "x"}, {"deny": ["a b.com"]}, {"deny": ["../etc"]}, {"deny": "ads.com"}, {"upstreams": ["evil"]},
                    {"upstreams": ["1.1.1.1:99999"]}, {"upstreams": []}, {"clients": ["nope"]}, {"rate_per_sec": 0},
                    {"cache_entries": 10 ** 9}, {"allow": ["x" * 300 + ".com"]}):
            with self.subTest(bad=bad), self.assertRaises(shield.DnsError):
                shield.update_config(bad)
        self.assertFalse(shield.CONFIG_FILE.exists())

    def test_paths_cannot_be_changed_from_the_api(self):
        data = shield.update_config({"listen": "0.0.0.0:1", "state_dir": "/etc", "lists": [{"path": "/etc/shadow"}]})
        self.assertEqual((data["listen"], data["lists"]), ("0.0.0.0:53", []))
        self.assertNotEqual(data["state_dir"], "/etc")

    def test_upstream_forms_are_normalised(self):
        self.assertEqual(shield.upstreams(["1.1.1.1", "9.9.9.9:5353", "::1", "[2001:db8::1]:53"]),
                         ["1.1.1.1:53", "9.9.9.9:5353", "[::1]:53", "[2001:db8::1]:53"])


class ListTests(Sandbox):
    def test_only_public_https_addresses_are_accepted(self):
        for url in ("http://example.com/l", "https://127.0.0.1/l", "https://user:pw@example.com/l", "ftp://example.com/l", "https:///x"):
            with self.subTest(url=url), self.assertRaises(shield.DnsError):
                shield.check_url(url)
        private = [(2, 1, 6, "", ("10.0.0.5", 443))]
        with mock.patch("socket.getaddrinfo", return_value=private), self.assertRaises(shield.DnsError):
            shield.check_url("https://rebind.example.com/l")
        public = [(2, 1, 6, "", ("93.184.216.34", 443))]
        with mock.patch("socket.getaddrinfo", return_value=public):
            self.assertEqual(shield.check_url("https://example.com/l"), "https://example.com/l")

    def test_download_stores_the_list_and_registers_it(self):
        async def run():
            with mock.patch.object(shield, "check_url"), \
                    mock.patch.object(shield, "fetch", mock.AsyncMock(return_value=b"# c\n0.0.0.0 ads.one.com\n0.0.0.0 ads.two.com\n")):
                return await shield.add_list(preset="ads-unified")
        added = asyncio.run(run())
        self.assertEqual((added["id"], added["entries"], added["category"]), ("ads-unified", 2, "ads"))
        self.assertTrue((shield.LISTS / "ads-unified.txt").is_file())
        self.assertEqual(shield.read_config()["lists"][0]["path"], str(shield.LISTS / "ads-unified.txt"))
        shield.remove_list("ads-unified")
        self.assertEqual(shield.read_config()["lists"], [])
        self.assertFalse((shield.LISTS / "ads-unified.txt").exists())

    def test_empty_unknown_and_malicious_lists_are_refused(self):
        async def run(**kwargs):
            with mock.patch.object(shield, "check_url"), mock.patch.object(shield, "fetch", mock.AsyncMock(return_value=b"# only comments\n")):
                return await shield.add_list(**kwargs)
        for kwargs in ({"preset": "nope"}, {"url": "https://example.com/l", "category": "evil"}, {"preset": "ads-unified"}):
            with self.subTest(kwargs=kwargs), self.assertRaises(shield.DnsError):
                asyncio.run(run(**kwargs))
        for identifier in ("../../etc/passwd", "a", "x" * 50, "missing-one"):
            with self.subTest(identifier=identifier), self.assertRaises(shield.DnsError):
                shield.remove_list(identifier)


class ApiTests(Sandbox):
    def setUp(self):
        super().setUp()
        app = FastAPI()
        app.include_router(dns_api.router)
        app.dependency_overrides[require_admin] = lambda: "admin"
        self.client = TestClient(app)

    def test_status_config_and_validation_errors(self):
        status = self.client.get("/api/firewall/dns").json()
        self.assertEqual(status["config"]["mode"], "nxdomain")
        self.assertEqual({p["id"] for p in status["presets"]}, set(shield.PRESETS))
        changed = self.client.put("/api/firewall/dns/config", json={"mode": "refused"}, headers=HEADERS)
        self.assertEqual(changed.json()["config"]["mode"], "refused")
        self.assertEqual(self.client.put("/api/firewall/dns/config", json={"mode": "bad"}, headers=HEADERS).status_code, 400)
        self.assertEqual(self.client.put("/api/firewall/dns/config", json=[1], headers=HEADERS).status_code, 400)
        self.assertEqual(self.client.post("/api/firewall/dns/test", json={"name": "a b"}, headers=HEADERS).status_code, 400)
        self.assertEqual(self.client.delete("/api/firewall/dns/lists/BAD_ID", headers=HEADERS).status_code, 400)

    def test_service_needs_the_installed_engine(self):
        with mock.patch.object(shield, "BIN", self.tmp / "missing"):
            self.assertEqual(self.client.post("/api/firewall/dns/service", json={"run": True}, headers=HEADERS).status_code, 400)

    def test_enabling_frees_port_53_and_a_failure_restores_it(self):
        calls = []

        async def fake(*args):
            calls.append(args)
            return (1, "boom") if args[0] == "enable" else (0, "")

        dropin = self.tmp / "resolved.conf"
        with mock.patch.object(shield, "BIN", self.tmp), mock.patch.object(shield, "systemctl", fake), \
                mock.patch.object(shield, "RESOLVED_DROPIN", dropin), mock.patch.object(shield.Path, "is_dir", return_value=True):
            with self.assertRaises(shield.DnsError):
                asyncio.run(shield.set_service(True))
            self.assertFalse(dropin.exists())
            self.assertIn(("restart", "systemd-resolved"), calls)

    def test_every_route_requires_the_admin_dependency(self):
        for route in dns_api.router.routes:
            dependants = [d.call for d in route.dependant.dependencies]
            self.assertIn(require_admin, dependants, route.path)


def free_port() -> int:
    with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as sock:
        sock.bind(("127.0.0.1", 0))
        return sock.getsockname()[1]


def fake_upstream(port: int):
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind(("127.0.0.1", port))
    sock.settimeout(0.2)
    return sock


@unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-dns non compilato")
class EngineProcessTests(Sandbox):
    def test_real_binary_blocks_and_forwards_through_the_python_client(self):
        listen, upstream_port = free_port(), free_port()
        upstream = fake_upstream(upstream_port)
        shield.write_config({**shield.DEFAULTS, "listen": f"127.0.0.1:{listen}", "upstreams": [f"127.0.0.1:{upstream_port}"],
                             "deny": ["ads.example.com"], "state_dir": str(self.tmp / "state")})
        process = subprocess.Popen([str(REAL_BIN), str(shield.CONFIG_FILE)], stderr=subprocess.PIPE)
        self.addCleanup(process.kill)
        self.addCleanup(upstream.close)
        time.sleep(1.0)
        blocked = shield.lookup_sync("tracker.ads.example.com", listen)
        self.assertEqual((blocked["blocked"], blocked["rcode"]), (True, 3))
        import threading

        def answer():
            while True:
                try:
                    request, peer = upstream.recvfrom(2048)
                except socket.timeout:
                    if process.poll() is not None:
                        return
                    continue
                except OSError:
                    return
                end = request.index(b"\0", 12) + 5
                reply = request[:2] + b"\x81\x80" + request[4:6] + b"\x00\x01\x00\x00\x00\x00" + request[12:end]
                reply += b"\xc0\x0c\x00\x01\x00\x01\x00\x00\x00\x78\x00\x04\x5d\xb8\xd8\x22"
                upstream.sendto(reply, peer)
        threading.Thread(target=answer, daemon=True).start()
        allowed = shield.lookup_sync("example.org", listen)
        self.assertEqual((allowed["blocked"], allowed["addresses"]), (False, ["93.184.216.34"]))
        time.sleep(0.2)
        process.terminate()
        self.assertEqual(process.wait(timeout=10), 0)
        self.assertTrue((self.tmp / "state" / "stats.json").is_file())


if __name__ == "__main__":
    unittest.main()
