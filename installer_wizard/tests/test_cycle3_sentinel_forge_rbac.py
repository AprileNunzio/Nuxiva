import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.agent import commands as agent_commands
from agenti.authz import gate, principal
from agenti.authz.principal import Principal, Strength
from agenti.chat import context as request_context
from agenti.models3d import generator as m3d_gen
from agenti.sentinel import journal as sentinel_journal
from agenti.sentinel import vault as sentinel_vault


class Cycle3AgentForgeGuardsTest(unittest.TestCase):
    def test_strong_catches_widget_tool_and_feature_creation(self):
        with mock.patch.object(agent_commands, "enabled", return_value=True), \
             mock.patch.object(agent_commands, "_approvals", return_value=[]), \
             mock.patch.object(agent_commands.agent, "has_pending", return_value=False):
            self.assertTrue(agent_commands.strong("Crea un nuovo strumento per convertire Newton-metri in kg-cm"))
            self.assertTrue(agent_commands.strong("Crea un nuovo widget per mostrare temperatura e umidità della serra"))
            self.assertTrue(agent_commands.strong("Crea una nuova funzionalità di analisi termica"))

    def test_guest_is_blocked_before_agent_runs_and_owner_selects_forge(self):
        prompt = "Crea un nuovo strumento per convertire Newton-metri in kg-cm"
        guest = Principal(slug="ospite", role="guest", strength=Strength.NONE, factors=())
        tok = principal.act_as(guest)
        try:
            with mock.patch.object(agent_commands, "_approvals", return_value=[]), \
                 mock.patch.object(agent_commands.agent, "has_pending", return_value=False), \
                 mock.patch.object(agent_commands.agent, "run", new=mock.AsyncMock(return_value="ok")) as run_mock:
                reply, ui = asyncio.run(agent_commands.answer(prompt))
                self.assertEqual(ui, {"mode": "face"})
                self.assertTrue(reply)
                run_mock.assert_not_awaited()
        finally:
            principal.current.reset(tok)

        owner = Principal(slug="owner", role="owner", strength=Strength.STRONG, factors=("password",))
        tok = principal.act_as(owner)
        seen: list[str] = []

        async def _capture_run(_text: str) -> str:
            seen.append(request_context.specialist.get())
            return "creato"

        try:
            with mock.patch.object(agent_commands, "_approvals", return_value=[]), \
                 mock.patch.object(agent_commands.agent, "has_pending", return_value=False), \
                 mock.patch.object(agent_commands.agent, "run", side_effect=_capture_run) as run_mock:
                reply, _ = asyncio.run(agent_commands.answer(prompt))
                self.assertEqual(reply, "creato")
                self.assertEqual(seen, ["forge"])
                run_mock.assert_awaited_once()
        finally:
            principal.current.reset(tok)


class Cycle3GateWithinRoleTest(unittest.TestCase):
    def test_within_role_hides_capability_denied_tools_from_anonymous(self):
        anon = Principal(slug="", role="anonymous", strength=Strength.NONE, factors=())
        tok = principal.act_as(anon)
        try:
            self.assertFalse(gate.within_role("serverops_ask_team"))
            self.assertTrue(gate.within_role("software_plan"))
            self.assertTrue(gate.within_role("software_list"))
        finally:
            principal.current.reset(tok)


class Cycle3SentinelJournalRecoveryTest(unittest.TestCase):
    def test_append_quarantines_broken_chain_and_resumes_recording(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            day = "2026-12-06"
            with mock.patch.object(sentinel_vault, "STATE_DIR", root):
                log_path = sentinel_vault.day_path(day)
                log_path.write_bytes(b"broken-chain-evidence")
                fake_engine = mock.Mock()
                fake_engine.new_day_key.return_value = b"k" * 32
                fake_engine.verify.side_effect = ValueError("sentinel.chain.broken: 206")
                fake_engine.append.return_value = (b"frame-1", "head-1")
                fake_engine.checkpoint.return_value = b"sig-1"
                j = sentinel_journal.Journal(clock=lambda: 1_796_560_000.0)
                j.swept_at = 1_796_560_000.0
                with mock.patch.object(j, "ready", return_value=fake_engine):
                    event_id = j.append({
                        "id": "evt001", "at_ms": 1_796_560_000_000, "kind": "access.denied",
                        "subject": {"type": "guest", "id": 1}, "place": None,
                        "narrative": {"key": "sentinel.access.denied", "params": {}},
                        "sensitivity": "household", "source": "authz", "links": [],
                    })
                self.assertEqual(event_id, "evt001")
                self.assertEqual(log_path.read_bytes(), b"frame-1")
                broken_files = list((root / "sentinel" / "days").glob("2026-12-06.broken.*"))
                self.assertEqual(len(broken_files), 1)
                self.assertEqual(broken_files[0].read_bytes(), b"broken-chain-evidence")

    def test_sweep_isolates_corrupted_day_and_continues(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            with mock.patch.object(sentinel_vault, "STATE_DIR", root):
                for day in ("2026-12-04", "2026-12-05"):
                    sentinel_vault.key_path(day).write_bytes(b"k" * 32)
                    sentinel_vault.day_path(day).write_bytes(b"raw")
                fake_engine = mock.Mock()
                fake_engine.day_expired.return_value = False
                def _compact(key, day, data, now_ms):
                    if day == "2026-12-04":
                        raise ValueError("sentinel.chain.broken: 12")
                    return (b"compacted", "head", 3)
                fake_engine.compact.side_effect = _compact
                fake_engine.verify.return_value = ("head", 1, 9, False)
                fake_engine.checkpoint.return_value = b"sig"
                j = sentinel_journal.Journal(clock=lambda: 1_796_560_000.0)
                with mock.patch.object(j, "ready", return_value=fake_engine):
                    out = j.sweep()
                self.assertEqual(out["corrupted"], ["2026-12-04"])
                self.assertEqual(out["trimmed"], 3)


class Cycle3Models3dAndTaskbarI18nTest(unittest.TestCase):
    def test_clean_title_replaces_generic_placeholders(self):
        self.assertEqual(
            m3d_gen._clean_title("Oggetto da modellare", "Progetta in CAD 3D un giunto flangiato cilindrico"),
            "Giunto flangiato cilindrico",
        )
        self.assertEqual(m3d_gen._clean_title("Ingranaggio elicoidale", "crea ingranaggio"), "Ingranaggio elicoidale")

    def test_admin_taskbar_locales_include_os_network(self):
        lang_dir = Path(__file__).resolve().parents[2] / "client_web" / "src" / "app_shell" / "language"
        for code in ("it", "en", "fr", "es"):
            data = json.loads((lang_dir / f"{code}.json").read_text(encoding="utf-8"))
            self.assertTrue(data["dictionary"].get("os_network"), code)


if __name__ == "__main__":
    unittest.main()
