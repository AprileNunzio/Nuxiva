import datetime
import http.server
import ssl
import tempfile
import threading
import unittest
from pathlib import Path

import requests
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import ec
from cryptography.x509.oid import NameOID

from agenti.serverops import keystore as ks, winrm_channel


def _certificate(directory: Path):
    key = ec.generate_private_key(ec.SECP256R1())
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "winhost")])
    now = datetime.datetime.now(datetime.timezone.utc)
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key()).serial_number(x509.random_serial_number())
            .not_valid_before(now - datetime.timedelta(minutes=1)).not_valid_after(now + datetime.timedelta(days=1)).sign(key, hashes.SHA256()))
    cert_file, key_file = directory / "c.pem", directory / "k.pem"
    cert_file.write_bytes(cert.public_bytes(serialization.Encoding.PEM))
    key_file.write_bytes(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
    return cert_file, key_file, cert.fingerprint(hashes.SHA256()).hex()


class _Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Content-Length", "2")
        self.end_headers()
        self.wfile.write(b"ok")

    def log_message(self, *args):
        return


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class PinnedTlsCase(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        cert_file, key_file, self.fingerprint = _certificate(Path(tmp.name))
        context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(cert_file, key_file)
        self.server = http.server.HTTPServer(("127.0.0.1", 0), _Handler)
        self.server.socket = context.wrap_socket(self.server.socket, server_side=True)
        self.port = self.server.server_address[1]
        threading.Thread(target=self.server.serve_forever, daemon=True).start()
        self.addCleanup(self.server.server_close)
        self.addCleanup(self.server.shutdown)

    def test_matching_fingerprint_connects(self):
        session = winrm_channel.pinned_session("sha256:" + self.fingerprint)
        self.assertEqual(session.get(f"https://127.0.0.1:{self.port}/", timeout=5).text, "ok")

    def test_changed_certificate_is_refused(self):
        session = winrm_channel.pinned_session("sha256:" + "0" * 64)
        with self.assertRaises(requests.exceptions.SSLError):
            session.get(f"https://127.0.0.1:{self.port}/", timeout=5)

    async def test_scan_reports_the_certificate_fingerprint(self):
        self.assertEqual(await winrm_channel.scan("127.0.0.1", self.port), "sha256:" + self.fingerprint)


if __name__ == "__main__":
    unittest.main()
