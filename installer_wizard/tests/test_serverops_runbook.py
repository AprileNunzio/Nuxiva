import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import asyncssh

from agenti.serverops import executor, keystore as ks, runbook, service

PASSWORD = "S3cret-pass-99"
RUNS: list[str] = []


class _Server(asyncssh.SSHServer):
    def begin_auth(self, username):
        return True

    def password_auth_supported(self):
        return True

    def validate_password(self, username, password):
        return username == "deploy" and password == PASSWORD


async def _handle(process):
    RUNS.append(process.command)
    if process.command.startswith("fail"):
        process.stdout.write("boom\n")
        process.exit(3)
        return
    process.stdout.write(f"ran:{process.command}\n")
    process.exit(0)


@unittest.skipUnless(ks.available(), "modulo nativo non compilato")
class RunbookCase(unittest.IsolatedAsyncioTestCase):
    async def asyncSetUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        base = Path(tmp.name)
        patches = {"ROOT": base / "serverops", "KEY": base / "serverops.key", "VAULT_FILE": base / "serverops" / "vault.sealed", "PINS_FILE": base / "serverops" / "pins.sealed", "LEDGER_KEY": base / "ledger.key", "LEDGER_FILE": base / "serverops" / "ledger.jsonl"}
        for name, value in patches.items():
            patcher = mock.patch.object(ks, name, value)
            patcher.start()
            self.addCleanup(patcher.stop)
        patcher = mock.patch.object(runbook, "ROOT", base / "runbooks")
        patcher.start()
        self.addCleanup(patcher.stop)
        ks.keystore._inner = None
        ks.audit._inner = None
        RUNS.clear()
        self.base = base
        self.key = asyncssh.generate_private_key("ssh-ed25519")
        self.server = await asyncssh.listen("127.0.0.1", 0, server_factory=_Server, server_host_keys=[self.key], process_factory=_handle)
        self.port = self.server.sockets[0].getsockname()[1]
        self.addAsyncCleanup(self._close)
        service.store_credential("box", "password", "127.0.0.1", "deploy", PASSWORD, 600_000, 50)
        service.pin_host("127.0.0.1", self.port, self.key.get_fingerprint("sha256"))

    async def _close(self):
        self.server.close()
        await self.server.wait_closed()
        ks.keystore._inner = None
        ks.audit._inner = None

    def step(self, step_id, command, **extra):
        return {"id": step_id, "credential": "box", "host": "127.0.0.1", "user": "deploy", "port": self.port, "command": command, **extra}

    async def test_all_steps_pass_and_outcome_is_verified(self):
        out = await runbook.start("sito", [self.step("a", "uptime", expect={"contains": "ran:uptime"}), self.step("b", "df -h")])
        self.assertEqual(out["status"], "completed")
        self.assertTrue(out["verified"])
        self.assertEqual(RUNS, ["uptime", "df -h"])
        self.assertNotIn("token", out)

    async def test_failure_stops_the_run_and_blocks_verification(self):
        out = await runbook.start("sito", [self.step("a", "fail now"), self.step("b", "uptime")])
        self.assertEqual(out["status"], "failed")
        self.assertEqual(out["failed_step"], "a")
        self.assertFalse(out["verified"])
        self.assertEqual(RUNS, ["fail now"])

    async def test_unmet_expectation_fails_even_with_exit_zero(self):
        out = await runbook.start("sito", [self.step("a", "uptime", expect={"contains": "assente"})])
        self.assertEqual(out["status"], "failed")

    async def test_retry_resumes_from_failed_step_only(self):
        out = await runbook.start("sito", [self.step("a", "uptime"), self.step("b", "uptime", expect={"contains": "x-assente"})])
        self.assertEqual(out["failed_step"], "b")
        again = await runbook.retry(out["id"])
        self.assertEqual(again["status"], "failed")
        self.assertEqual(RUNS, ["uptime", "uptime", "uptime"])

    async def test_destructive_step_waits_then_resume_completes(self):
        out = await runbook.start("pulizia", [self.step("a", "uptime"), self.step("b", "rm -rf /srv/old"), self.step("c", "df -h")])
        self.assertEqual(out["status"], "awaiting_confirmation")
        self.assertEqual(RUNS, ["uptime"])
        self.assertEqual(out["plan"]["effect"], "destructive")
        self.assertNotIn("token", json.dumps(out))
        self.assertNotIn("token", json.dumps(runbook.get(out["id"])))
        done = await runbook.resume(out["id"])
        self.assertEqual(done["status"], "completed")
        self.assertEqual(RUNS, ["uptime", "rm -rf /srv/old", "df -h"])
        with self.assertRaises(ValueError):
            await runbook.resume(out["id"])

    async def test_expired_confirmation_is_reissued_on_resume(self):
        out = await runbook.start("pulizia", [self.step("b", "rm -rf /srv/old")])
        executor._pending.clear()
        again = await runbook.resume(out["id"])
        self.assertEqual(again["status"], "awaiting_confirmation")
        self.assertEqual(RUNS, [])
        done = await runbook.resume(out["id"])
        self.assertEqual(done["status"], "completed")

    async def test_dry_run_never_connects_and_lists_confirmations(self):
        out = await runbook.start("pulizia", [self.step("a", "uptime"), self.step("b", "rm -rf /srv/old"), {"id": "v", "kind": "verify", "url": "https://esempio.invalid"}], dry_run=True)
        self.assertEqual(out["status"], "dry_run")
        self.assertEqual(out["confirmations"], ["b"])
        self.assertEqual(RUNS, [])
        self.assertEqual(runbook.runs(), [])

    async def test_verify_gate_failure_marks_run_failed(self):
        out = await runbook.start("sito", [self.step("a", "uptime"), {"id": "v", "kind": "verify", "url": "http://127.0.0.1:1/"}])
        self.assertEqual(out["status"], "failed")
        self.assertEqual(out["failed_step"], "v")
        self.assertFalse(out["verified"])

    async def test_secret_inside_a_command_is_refused_and_nothing_is_saved(self):
        with self.assertRaises(ValueError) as caught:
            await runbook.start("sito", [self.step("a", "mysql --password=Hunter2xyz -e status")])
        self.assertEqual(str(caught.exception), "remote.runbook.secret")
        self.assertEqual(runbook.runs(), [])
        self.assertEqual(RUNS, [])

    async def test_saved_run_never_holds_the_credential_secret(self):
        await runbook.start("sito", [self.step("a", "uptime")])
        raw = "".join(p.read_text() for p in (self.base / "runbooks").glob("*.json"))
        self.assertNotIn(PASSWORD, raw)

    async def test_invalid_definitions_are_rejected(self):
        bad = [[], [self.step("a", "x"), self.step("a", "y")], [self.step("A B", "x")], [{"id": "a", "kind": "shell"}], [self.step("a", "x", expect={"regex": "."})], [{"id": "a", "kind": "exec"}], "no"]
        for steps in bad:
            with self.assertRaises(ValueError):
                await runbook.start("x", steps)

    async def test_unknown_run_id_is_rejected(self):
        for rid in ("", "../../etc/passwd", "x" * 20):
            with self.assertRaises(ValueError):
                runbook.get(rid)


if __name__ == "__main__":
    unittest.main()
