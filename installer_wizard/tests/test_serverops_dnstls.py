import asyncio
import datetime
import http.server
import ipaddress
import socket
import ssl
import struct
import tempfile
import threading
import unittest
from pathlib import Path
from unittest import mock

from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import NameOID

from agenti.serverops import certcheck, dnscheck


def _encode_name(name):
    return b"".join(bytes([len(p)]) + p.encode() for p in name.split(".")) + b"\x00"


class FakeDns:
    def __init__(self, zone, wrong_id=False):
        self.zone, self.wrong_id = zone, wrong_id
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(("127.0.0.1", 0))
        self.port = self.sock.getsockname()[1]
        self.thread = threading.Thread(target=self.serve, daemon=True)
        self.thread.start()

    def serve(self):
        while True:
            try:
                data, peer = self.sock.recvfrom(512)
            except OSError:
                return
            ident = struct.unpack("!H", data[:2])[0]
            end = 12
            while data[end]:
                end += data[end] + 1
            question = data[12:end + 1]
            rtype = struct.unpack("!H", data[end + 1:end + 3])[0]
            name = ".".join(p.decode() for p in self._labels(data[12:end + 1]))
            values = self.zone.get((name, rtype), [])
            answers = b"".join(b"\xc0\x0c" + struct.pack("!HHIH", rtype, 1, 300, len(v)) + v for v in values)
            flags = 0x8180 if values or (name, rtype) in self.zone or self.zone.get("exists") else 0x8183
            reply = struct.pack("!HHHHHH", (ident + 1) % 65536 if self.wrong_id else ident, flags, 1, len(values), 0, 0) + question + struct.pack("!HH", rtype, 1) + answers
            self.sock.sendto(reply, peer)

    @staticmethod
    def _labels(raw):
        out, i = [], 0
        while raw[i]:
            out.append(raw[i + 1:i + 1 + raw[i]])
            i += raw[i] + 1
        return out

    def close(self):
        self.sock.close()


def ip4(text):
    return ipaddress.IPv4Address(text).packed


class DnsCase(unittest.IsolatedAsyncioTestCase):
    def serve(self, zone, **kw):
        server = FakeDns(zone, **kw)
        self.addCleanup(server.close)
        patcher = mock.patch.object(dnscheck, "PORT", server.port)
        patcher.start()
        self.addCleanup(patcher.stop)
        return server

    def test_query_parses_a_records(self):
        self.serve({("sito.example.com", 1): [ip4("203.0.113.7")]})
        out = dnscheck.query("Sito.Example.com.", "A", "127.0.0.1")
        self.assertEqual(out["answers"], [{"type": "A", "value": "203.0.113.7", "ttl": 300}])

    async def test_expected_records_match_on_every_resolver(self):
        self.serve({("sito.example.com", 1): [ip4("203.0.113.7")], ("sito.example.com", 257): [b"\x00\x05issueletsencrypt.org"]})
        out = await dnscheck.check_dns("sito.example.com", {"A": ["203.0.113.7"]}, ["127.0.0.1"])
        statuses = {c["id"]: c["status"] for c in out["checks"]}
        self.assertEqual(statuses["dns.a@127.0.0.1"], "pass")
        self.assertNotIn("dns.propagation", statuses)
        self.assertEqual(statuses["dns.caa"], "pass")
        self.assertTrue(out["verified"])

    async def test_propagation_is_partial_when_resolvers_disagree(self):
        def fake(domain, record, resolver):
            value = "203.0.113.7" if resolver == "192.0.2.1" else "198.51.100.9"
            return {"ok": True, "rcode": 0, "answers": [{"type": record, "value": value, "ttl": 60}] if record == "A" else []}

        with mock.patch.object(dnscheck, "_lookup", fake):
            partial = await dnscheck.check_dns("sito.example.com", {"A": ["203.0.113.7"]}, ["192.0.2.1", "192.0.2.2"])
            same = await dnscheck.check_dns("sito.example.com", {"A": ["198.51.100.9"]}, ["192.0.2.2", "192.0.2.3"])
        self.assertEqual({c["id"]: c["status"] for c in partial["checks"]}["dns.propagation"], "warn")
        self.assertEqual({c["id"]: c["status"] for c in same["checks"]}["dns.propagation"], "pass")

    async def test_wrong_address_fails_and_is_not_verified(self):
        self.serve({("sito.example.com", 1): [ip4("198.51.100.9")]})
        out = await dnscheck.check_dns("sito.example.com", {"A": ["203.0.113.7"]}, ["127.0.0.1"])
        self.assertEqual({c["id"]: c["status"] for c in out["checks"]}["dns.a@127.0.0.1"], "fail")
        self.assertFalse(out["verified"])

    async def test_nxdomain_fails_resolution(self):
        self.serve({})
        out = await dnscheck.check_dns("assente.example.com", None, ["127.0.0.1"])
        self.assertEqual(out["checks"][0]["status"], "fail")

    async def test_forged_transaction_id_is_not_accepted(self):
        self.serve({("sito.example.com", 1): [ip4("203.0.113.7")]}, wrong_id=True)
        out = await dnscheck.check_dns("sito.example.com", {"A": ["203.0.113.7"]}, ["127.0.0.1"])
        self.assertEqual(out["checks"][0]["status"], "not_run")
        self.assertFalse(out["verified"])

    def test_pointer_loops_are_rejected(self):
        data = b"\x00" * 12 + b"\xc0\x0c"
        with self.assertRaises(dnscheck.DnsError):
            dnscheck._read_name(data, 12)

    async def test_invalid_inputs_are_rejected(self):
        for domain, resolvers in (("bad domain.com", None), ("localhost", None), ("sito.example.com", ["169.254.169.254"]), ("sito.example.com", ["0.0.0.0"]), ("sito.example.com", ["dns.google"])):
            with self.assertRaises(dnscheck.DnsError):
                await dnscheck.check_dns(domain, None, resolvers)
        with self.assertRaises(dnscheck.DnsError):
            await dnscheck.check_dns("sito.example.com", {"SOA": ["x"]}, ["127.0.0.1"])


def _certificate(directory, names, days=1, self_signed=True):
    key = ec.generate_private_key(ec.SECP256R1())
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "winhost")])
    now = datetime.datetime.now(datetime.timezone.utc)
    builder = (x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key()).serial_number(x509.random_serial_number())
               .not_valid_before(now - datetime.timedelta(minutes=1)).not_valid_after(now + datetime.timedelta(days=days)))
    if names:
        builder = builder.add_extension(x509.SubjectAlternativeName([x509.DNSName(n) for n in names]), critical=False)
    cert = builder.sign(key, hashes.SHA256())
    cert_file, key_file = directory / "c.pem", directory / "k.pem"
    cert_file.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    key_file.write_bytes(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    return cert_file, key_file


class _Quiet(http.server.BaseHTTPRequestHandler):
    def log_message(self, *args):
        return


class CertCase(unittest.IsolatedAsyncioTestCase):
    def serve(self, names, days=1):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        cert_file, key_file = _certificate(Path(tmp.name), names, days)
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert_file, key_file)
        server = http.server.HTTPServer(("127.0.0.1", 0), _Quiet)
        server.socket = context.wrap_socket(server.socket, server_side=True)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        return server.server_address[1]

    async def test_self_signed_certificate_is_flagged(self):
        port = self.serve([])
        out = await certcheck.check_certificate("127.0.0.1", port)
        statuses = {c["id"]: c["status"] for c in out["checks"]}
        self.assertEqual(statuses["cert.trusted"], "fail")
        self.assertEqual(statuses["cert.hostname"], "fail")
        self.assertEqual(statuses["cert.self_signed"], "warn")
        self.assertEqual(statuses["cert.key"], "pass")
        self.assertEqual(statuses["cert.signature"], "pass")
        self.assertEqual(statuses["cert.expiry"], "warn")
        self.assertFalse(out["verified"])

    async def test_unreachable_port_is_a_failure_not_a_pass(self):
        sock = socket.socket()
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
        sock.close()
        out = await certcheck.check_certificate("127.0.0.1", port)
        self.assertEqual(out["checks"][0]["status"], "fail")
        self.assertFalse(out["verified"])

    def test_wildcard_matches_one_label_only(self):
        self.assertTrue(certcheck._matches("a.example.com", ["*.example.com"]))
        self.assertFalse(certcheck._matches("a.b.example.com", ["*.example.com"]))
        self.assertFalse(certcheck._matches("example.com", ["*.example.com"]))
        self.assertTrue(certcheck._matches("example.com", ["Example.com"]))

    def test_issue_script_is_quoted_and_rejects_injection(self):
        script = certcheck.issue_script("sito.example.com", "admin@example.com", "/var/www/html")
        self.assertIn("DOMAIN='sito.example.com'", script)
        self.assertIn("set -euo pipefail", script)
        for args in (("sito.example.com;rm -rf /", "a@b.it", "/var/www"), ("sito.example.com", "a@b.it;id", "/var/www"), ("sito.example.com", "a@b.it", "/var/www/../etc"), ("sito.example.com", "a@b.it", "relativo"), ("sito.example.com", "a@b.it", "/var/www; id")):
            with self.assertRaises(ValueError):
                certcheck.issue_script(*args)

    async def test_issue_script_passes_bash_syntax_when_available(self):
        import shutil
        import subprocess
        if shutil.which("bash") is None:
            self.skipTest("bash assente")
        script = certcheck.issue_script("sito.example.com", "admin@example.com", "/var/www/html")
        proc = await asyncio.to_thread(subprocess.run, ["bash", "-n"], input=script.encode(), capture_output=True)
        self.assertEqual(proc.returncode, 0)


if __name__ == "__main__":
    unittest.main()
