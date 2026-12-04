import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import asyncssh

from agenti.serverops import executor, keystore as ks, service, ssh

PASSWORD = "S3cret-pass-99"


class _Server(asyncssh.SSHServer):
    attempts = 0

    def begin_auth(self, username):
        return True

    def password_auth_supported(self):
        return True

    def validate_password(self, username, password):
        _Server.attempts += 1
        return username == "deploy" and password == PASSWORD


async def _handle(process):
    process.stdout.write(f"ran:{process.command}\n")
    process.exit(0)


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class SshCase(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        (base / "remote").mkdir()
        patches = {"ROOT": base / "serverops", "KEY": base / "serverops.key", "VAULT_FILE": base / "serverops" / "vault.sealed", "PINS_FILE": base / "serverops" / "pins.sealed", "LEDGER_KEY": base / "ledger.key", "LEDGER_FILE": base / "serverops" / "ledger.jsonl"}
        for name, value in patches.items():
            patcher = mock.patch.object(ks, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(ssh, "WORK", base / "work")
        patcher.start()
        self.addCleanup(patcher.stop)
        ks.keystore._inner = None
        ks.audit._inner = None
        self.base = base
        _Server.attempts = 0
        self.key = asyncssh.generate_private_key("ssh-ed25519")
        self.server = await asyncssh.listen(
            "127.0.0.1", 0, server_factory=_Server, server_host_keys=[self.key], process_factory=_handle,
            sftp_factory=lambda chan: asyncssh.SFTPServer(chan, chroot=str(base / "remote").encode()))
        self.port = self.server.sockets[0].getsockname()[1]
        self.fingerprint = self.key.get_fingerprint("sha256")
        self.addAsyncCleanup(self._close)
        service.store_credential("box", "password", "127.0.0.1", "deploy", PASSWORD, 600_000, 20)

    async def _close(self):
        self.server.close()
        await self.server.wait_closed()
        ks.keystore._inner = None
        ks.audit._inner = None

    async def test_scan_reports_fingerprint_without_authenticating(self):
        self.assertEqual(await ssh.scan("127.0.0.1", self.port), self.fingerprint)
        self.assertEqual(_Server.attempts, 0)

    async def test_unpinned_host_is_refused_before_password_is_sent(self):
        out = await executor.execute("box", "127.0.0.1", "deploy", "uptime", port=self.port)
        self.assertEqual(out["code"], "remote.host_key_unknown")
        self.assertEqual(out["fingerprint"], self.fingerprint)
        self.assertEqual(_Server.attempts, 0)

    async def test_changed_host_key_is_refused_before_password_is_sent(self):
        service.pin_host("127.0.0.1", self.port, "SHA256:" + "A" * 43)
        out = await executor.execute("box", "127.0.0.1", "deploy", "uptime", port=self.port)
        self.assertEqual(out["code"], "remote.host_key_mismatch")
        self.assertEqual(_Server.attempts, 0)

    async def test_pinned_host_runs_command_and_ledger_is_clean(self):
        service.pin_host("127.0.0.1", self.port, self.fingerprint)
        out = await executor.execute("box", "127.0.0.1", "deploy", f"df -h # {PASSWORD}", port=self.port)
        self.assertEqual(out["status"], "ok")
        self.assertIn("ran:", out["stdout"])
        raw = (self.base / "serverops" / "ledger.jsonl").read_text()
        self.assertNotIn(PASSWORD, raw)
        self.assertNotIn(PASSWORD, json.dumps(out))
        ks.audit._inner = None
        ks.audit.record("127.0.0.1", "deploy", "ssh", "read", "ok", "again")

    async def test_dry_run_never_connects(self):
        out = await executor.execute("box", "127.0.0.1", "deploy", "rm -rf /srv", port=self.port, dry_run=True)
        self.assertEqual(out["status"], "dry_run")
        self.assertEqual(out["plan"]["effect"], "destructive")
        self.assertEqual(_Server.attempts, 0)

    async def test_destructive_needs_confirmation_and_token_is_single_use(self):
        service.pin_host("127.0.0.1", self.port, self.fingerprint)
        out = await executor.execute("box", "127.0.0.1", "deploy", "rm -rf /srv/old", port=self.port)
        self.assertEqual(out["status"], "need_confirm")
        self.assertEqual(_Server.attempts, 0)
        done = await executor.confirm(out["token"])
        self.assertEqual(done["status"], "ok")
        with self.assertRaises(ValueError):
            await executor.confirm(out["token"])

    async def test_strict_mode_confirms_reads(self):
        with mock.patch.object(executor, "env_get", return_value="strict"):
            out = await executor.execute("box", "127.0.0.1", "deploy", "uptime", port=self.port)
        self.assertEqual(out["status"], "need_confirm")

    async def test_wrong_credential_binding_is_denied(self):
        service.pin_host("127.0.0.1", self.port, self.fingerprint)
        out = await executor.execute("box", "127.0.0.1", "root", "uptime", port=self.port)
        self.assertEqual(out["code"], "remote.host_mismatch")
        self.assertEqual(_Server.attempts, 0)

    async def test_sftp_roundtrip(self):
        service.pin_host("127.0.0.1", self.port, self.fingerprint)
        work = self.base / "work"
        work.mkdir(parents=True, exist_ok=True)
        (work / "site.html").write_text("<h1>ciao</h1>")
        put = await executor.transfer("box", "127.0.0.1", "deploy", "put", "site.html", "/index.html", self.port)
        self.assertEqual(put["status"], "ok")
        self.assertEqual((self.base / "remote" / "index.html").read_text(), "<h1>ciao</h1>")
        listing = await executor.transfer("box", "127.0.0.1", "deploy", "list", "/", port=self.port)
        self.assertIn("index.html", listing["entries"])
        got = await executor.transfer("box", "127.0.0.1", "deploy", "get", "/index.html", "back.html", self.port)
        self.assertEqual(got["status"], "ok")
        self.assertEqual((work / "back.html").read_text(), "<h1>ciao</h1>")
        escape = await executor.transfer("box", "127.0.0.1", "deploy", "put", "../../etc/passwd", "/x", self.port)
        self.assertEqual(escape["code"], "remote.path_denied")


if __name__ == "__main__":
    unittest.main()
