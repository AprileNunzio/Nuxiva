import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import asyncssh

from agenti.devstudio import workspace
from agenti.serverops import keystore as ks, scriptforge, service, ssh

PASSWORD = "Forge-pass-42"


def _isolation() -> bool:
    program = shutil.which("unshare")
    return bool(program) and subprocess.run([program, "--net", "--", "true"], capture_output=True, check=False).returncode == 0


class _Server(asyncssh.SSHServer):
    def begin_auth(self, username):
        return True

    def password_auth_supported(self):
        return True

    def validate_password(self, username, password):
        return username == "deploy" and password == PASSWORD


async def _handle(process):
    process.stdout.write(f"ran:{process.command}\n")
    process.exit(0)


@unittest.skipUnless(ks.available() and shutil.which("bash") and _isolation(), "modulo nativo, bash o isolamento di rete assenti")
class ForgeCase(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        (base / "remote" / "tmp").mkdir(parents=True)
        patches = [mock.patch.object(ks, n, v) for n, v in (("ROOT", base / "serverops"), ("KEY", base / "serverops.key"), ("VAULT_FILE", base / "serverops" / "vault.sealed"), ("PINS_FILE", base / "serverops" / "pins.sealed"), ("LEDGER_KEY", base / "ledger.key"), ("LEDGER_FILE", base / "serverops" / "ledger.jsonl"))]
        patches += [mock.patch.object(ssh, "WORK", base / "work"), mock.patch.object(workspace, "ROOT", base / "projects")]
        for patcher in patches:
            patcher.start()
            self.addCleanup(patcher.stop)
        (base / "projects").mkdir()
        ks.keystore._inner = None
        ks.audit._inner = None
        self.base = base
        key = asyncssh.generate_private_key("ssh-ed25519")
        self.server = await asyncssh.listen("127.0.0.1", 0, server_factory=_Server, server_host_keys=[key], process_factory=_handle,
                                            sftp_factory=lambda chan: asyncssh.SFTPServer(chan, chroot=str(base / "remote").encode()))
        self.port = self.server.sockets[0].getsockname()[1]
        self.addAsyncCleanup(self._close)
        service.pin_host("127.0.0.1", self.port, key.get_fingerprint("sha256"))
        service.store_credential("box", "password", "127.0.0.1", "deploy", PASSWORD, 600_000, 20)

    async def _close(self):
        self.server.close()
        await self.server.wait_closed()
        ks.keystore._inner = None
        ks.audit._inner = None

    async def test_valid_script_is_verified_uploaded_and_run(self):
        report = await scriptforge.forge("site", "bash", "setup.sh", "#!/bin/bash\nset -e\nmkdir -p /srv/www\n")
        self.assertTrue(report["verified"])
        out = await scriptforge.deliver("site", "bash", "setup.sh", "box", "127.0.0.1", "deploy", "/tmp", self.port)
        self.assertEqual(out["status"], "ok")
        self.assertIn("bash /tmp/setup.sh", out["stdout"])
        self.assertEqual((self.base / "remote" / "tmp" / "setup.sh").read_text(), "#!/bin/bash\nset -e\nmkdir -p /srv/www\n")

    async def test_broken_script_is_never_sent(self):
        report = await scriptforge.forge("site", "bash", "bad.sh", "if then fi (\n")
        self.assertFalse(report["verified"])
        out = await scriptforge.deliver("site", "bash", "bad.sh", "box", "127.0.0.1", "deploy", "/tmp", self.port)
        self.assertEqual(out["code"], "remote.unverified")
        self.assertFalse((self.base / "remote" / "tmp" / "bad.sh").exists())

    async def test_unavailable_checker_means_unverified_not_assumed_ok(self):
        real = shutil.which
        with mock.patch("agenti.devstudio.runner.shutil.which", side_effect=lambda name: None if name == "pwsh" else real(name)):
            report = await scriptforge.forge("site", "powershell", "x.ps1", "Get-Date\n")
        self.assertFalse(report["verified"])
        self.assertTrue(report["skipped"])

    async def test_destructive_script_waits_for_confirmation_before_upload(self):
        await scriptforge.forge("site", "bash", "wipe.sh", "#!/bin/bash\nrm -rf /srv/old\n")
        out = await scriptforge.deliver("site", "bash", "wipe.sh", "box", "127.0.0.1", "deploy", "/tmp", self.port)
        self.assertEqual(out["status"], "need_confirm")
        self.assertFalse((self.base / "remote" / "tmp" / "wipe.sh").exists())

    async def test_dry_run_shows_plan_without_upload(self):
        await scriptforge.forge("site", "bash", "ok.sh", "#!/bin/bash\necho hi\n")
        out = await scriptforge.deliver("site", "bash", "ok.sh", "box", "127.0.0.1", "deploy", "/tmp", self.port, dry_run=True)
        self.assertEqual(out["status"], "dry_run")
        self.assertEqual(out["plan"]["upload"], "/tmp/ok.sh")
        self.assertFalse((self.base / "remote" / "tmp" / "ok.sh").exists())

    async def test_python_script_with_trial_run(self):
        report = await scriptforge.forge("site", "python", "check.py", "print('ok')\n", trial_run=True)
        self.assertTrue(report["verified"])
        self.assertEqual([c["check"] for c in report["checks"]], ["python_compile", "python_run"])

    async def test_invalid_kind_and_filename(self):
        with self.assertRaises(workspace.DevError):
            await scriptforge.forge("site", "bash", "x.py", "echo")
        with self.assertRaises(workspace.DevError):
            await scriptforge.forge("site", "perl", "x.pl", "print")


if __name__ == "__main__":
    unittest.main()
