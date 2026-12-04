import json
import shutil
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.serverops import backup, keystore as ks, runbook


def _bash(script, cwd=None):
    return subprocess.run(["bash", "-c", script], capture_output=True, text=True, cwd=cwd)


@unittest.skipUnless(shutil.which("bash") and shutil.which("tar") and shutil.which("sha256sum"), "strumenti shell assenti")
class RealScriptsCase(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.base = Path(tmp.name)
        self.src = self.base / "sito"
        (self.src / "css").mkdir(parents=True)
        (self.src / "index.html").write_text("<h1>ciao</h1>")
        (self.src / "css" / "main file.css").write_text("body{margin:0}")
        self.dest = self.base / "backups"

    def run_backup(self, keep=0):
        return _bash(backup.backup_script([str(self.src)], str(self.dest), keep))

    def run_proof(self):
        return _bash(backup.restore_script(str(self.dest)))

    def test_backup_then_restore_proof_passes_on_real_files(self):
        made = self.run_backup()
        self.assertEqual(made.returncode, 0, made.stderr)
        self.assertIn("backup_ok:", made.stdout)
        proof = self.run_proof()
        self.assertEqual(proof.returncode, 0, proof.stderr)
        self.assertIn("restore_verified:2:", proof.stdout)

    def test_corrupted_archive_fails_the_proof(self):
        self.run_backup()
        archive = next(self.dest.glob("backup-*.tar.gz"))
        data = bytearray(archive.read_bytes())
        data[len(data) // 2] ^= 0xFF
        archive.write_bytes(bytes(data))
        proof = self.run_proof()
        self.assertNotEqual(proof.returncode, 0)
        self.assertNotIn("restore_verified", proof.stdout)

    def test_archive_with_different_content_fails_even_with_matching_checksum(self):
        self.run_backup()
        archive = next(self.dest.glob("backup-*.tar.gz"))
        (self.src / "index.html").write_text("<h1>alterato</h1>")
        other = self.base / "other.tar.gz"
        subprocess.run(["tar", "-C", "/", "-czf", str(other), str(self.src).lstrip("/")], check=True)
        archive.write_bytes(other.read_bytes())
        Path(str(archive) + ".sha256").write_text(_bash(f"sha256sum {archive}").stdout)
        proof = self.run_proof()
        self.assertEqual(proof.returncode, 4)
        self.assertIn("restore_mismatch", proof.stderr)
        self.assertNotIn("restore_verified", proof.stdout)

    def test_empty_source_never_reports_success(self):
        for item in list(self.src.rglob("*"))[::-1]:
            item.unlink() if item.is_file() else item.rmdir()
        made = self.run_backup()
        self.assertNotEqual(made.returncode, 0)
        self.assertNotIn("backup_ok", made.stdout)

    def test_retention_keeps_only_the_requested_archives(self):
        for stamp in ("20200101T000000Z", "20200102T000000Z", "20200103T000000Z"):
            self.dest.mkdir(exist_ok=True)
            for suffix in ("", ".sha256", ".manifest"):
                Path(f"{self.dest}/backup-{stamp}.tar.gz{suffix}").write_text("x")
        self.run_backup(keep=2)
        archives = sorted(p.name for p in self.dest.glob("backup-*.tar.gz"))
        self.assertEqual(len(archives), 2)
        self.assertEqual(len(list(self.dest.glob("*.manifest"))), 2)


class GenerationCase(unittest.TestCase):
    def test_invalid_paths_and_dest_are_rejected(self):
        bad = [["/"], ["/etc/../root"], ["relativo"], ["/var/www; id"], ["/proc/self"], [], ["/a"] * 21, ["/var/www$(id)"]]
        for paths in bad:
            with self.assertRaises(ValueError):
                backup.backup_script(paths, "/var/backups")
        for dest in ("/var/../etc", "no", "/x;y"):
            with self.assertRaises(ValueError):
                backup.restore_script(dest)
        with self.assertRaises(ValueError):
            backup.backup_script(["/var/www"], "/var/backups", keep=61)

    def test_restore_proof_has_no_destructive_verb(self):
        script = backup.restore_script("/var/backups/nuxiva")
        for token in ("rm ", "rm\t", "dd ", "sh -c"):
            self.assertNotIn(token, script)

    def test_scripts_pass_bash_syntax(self):
        if shutil.which("bash") is None:
            self.skipTest("bash assente")
        for script in (backup.backup_script(["/var/www", "/etc/nginx"], "/var/backups/nuxiva", 3), backup.restore_script("/var/backups/nuxiva")):
            self.assertEqual(subprocess.run(["bash", "-n"], input=script.encode(), capture_output=True).returncode, 0)

    def test_no_retention_means_no_deletion_command_at_all(self):
        script = backup.backup_script(["/var/www"], "/var/backups", 0)
        self.assertNotIn("rm ", script)
        self.assertIn("rm -f", backup.backup_script(["/var/www"], "/var/backups", 2))

    @unittest.skipUnless(ks.available(), "modulo nativo non compilato")
    def test_effect_is_write_without_retention_and_destructive_with_it(self):
        classify = ks.native_core.symbol("remote_classify")
        self.assertEqual(classify(backup.backup_script(["/var/www"], "/var/backups", 0)), "write")
        self.assertEqual(classify(backup.backup_script(["/var/www"], "/var/backups", 2)), "destructive")
        self.assertEqual(classify(backup.restore_script("/var/backups")), "write")


class RunbookDeliverCase(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.object(runbook, "ROOT", Path(tmp.name) / "runbooks")
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in ("audit",):
            patch = mock.patch.object(runbook, name, mock.Mock())
            patch.start()
            self.addCleanup(patch.stop)

    def verified(self, name):
        return {"file": name, "verified": True, "skipped": [], "checks": []}

    async def test_run_blocks_when_a_script_is_not_verified(self):
        async def forge(project, kind, filename, content, trial_run=False):
            return {"file": filename, "verified": filename != "restore_check.sh", "skipped": [], "checks": []}

        with mock.patch.object(backup.scriptforge, "forge", forge):
            out = await backup.run("c", "h.example", "deploy", ["/var/www"])
        self.assertEqual(out["status"], "blocked")
        self.assertEqual(out["code"], "remote.unverified")

    async def test_run_completes_only_when_both_markers_are_present(self):
        async def forge(project, kind, filename, content, trial_run=False):
            return self.verified(filename)

        outputs = iter([{"status": "ok", "exit_code": 0, "stdout": "backup_ok:/b/x.tar.gz\n"}, {"status": "ok", "exit_code": 0, "stdout": "restore_verified:2:/b/x.tar.gz\n"}])

        async def deliver(*args, **kwargs):
            return next(outputs)

        with mock.patch.object(backup.scriptforge, "forge", forge), mock.patch.object(runbook.scriptforge, "deliver", deliver):
            out = await backup.run("c", "h.example", "deploy", ["/var/www"])
        self.assertEqual(out["status"], "completed")
        self.assertTrue(out["verified"])

    async def test_missing_restore_marker_fails_the_run(self):
        async def forge(project, kind, filename, content, trial_run=False):
            return self.verified(filename)

        outputs = iter([{"status": "ok", "exit_code": 0, "stdout": "backup_ok:/b/x\n"}, {"status": "ok", "exit_code": 0, "stdout": "fatto\n"}])

        async def deliver(*args, **kwargs):
            return next(outputs)

        with mock.patch.object(backup.scriptforge, "forge", forge), mock.patch.object(runbook.scriptforge, "deliver", deliver):
            out = await backup.run("c", "h.example", "deploy", ["/var/www"])
        self.assertEqual(out["status"], "failed")
        self.assertEqual(out["failed_step"], "restore_proof")
        self.assertFalse(out["verified"])

    async def test_confirmation_pauses_the_deliver_step(self):
        async def forge(project, kind, filename, content, trial_run=False):
            return self.verified(filename)

        async def deliver(*args, **kwargs):
            return {"status": "need_confirm", "token": "t" * 24, "plan": {"effect": "destructive", "decision": "need_confirm"}}

        with mock.patch.object(backup.scriptforge, "forge", forge), mock.patch.object(runbook.scriptforge, "deliver", deliver):
            out = await backup.run("c", "h.example", "deploy", ["/var/www"], keep=3)
        self.assertEqual(out["status"], "awaiting_confirmation")
        self.assertNotIn("token", json.dumps(out))


if __name__ == "__main__":
    unittest.main()
