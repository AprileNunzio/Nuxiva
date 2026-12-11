import asyncio
import os
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.agent import registry
from agenti.tasks import mission_engine as engine
from agenti.tasks import mission_plan
from agenti.tasks import mission_runner as runner
from agenti.tasks import tools_missions

REAL_BIN = Path(__file__).resolve().parents[2] / "native" / "target" / "debug" / "nuxiva-mission"
BUDGET = {"runs": 6, "steps": 100, "tokens": 100000, "wall_s": 3600}


def run(coro):
    return asyncio.run(coro)


class PlanTest(unittest.TestCase):
    def test_milestones_are_clamped_and_fallback_is_honest(self):
        raw = {"milestones": [{"title": " Bozza ", "criteria": ["a", "", "b", "c", "d", "e"]}, {"title": "", "criteria": ["x"]},
                              "rotto", {"title": "Vuota", "criteria": []}]}
        self.assertEqual(mission_plan.milestones(raw, "g"), [{"title": "Bozza", "criteria": ["a", "b", "c"]}])
        fallback = mission_plan.milestones(None, "Aprire il negozio online")
        self.assertEqual(len(fallback), 1)
        self.assertIn("Aprire il negozio online", fallback[0]["criteria"][0])

    def test_verdict_is_bounded(self):
        self.assertEqual(mission_plan.verdict({"score": "250", "missing": ["x", {"a": 1}], "note": "ok"}),
                         {"score": 100, "missing": ["x"], "note": "ok"})
        self.assertEqual(mission_plan.verdict("rotto")["score"], 0)

    def test_brief_carries_feedback_and_rules(self):
        work = {"milestone": 1, "of": 3, "attempt": 1, "title": "Sito", "criteria": ["online"], "achieved": ["Bozza"],
                "feedback": ["manca il link"], "remaining": {"runs": 2, "steps": 10, "tokens": 5, "seconds": 600}}
        text = mission_plan.brief("Lanciare", work)
        for part in ("Tappa 2 di 3", "manca il link", "Bozza", "coda di approvazione", "10 minuti"):
            self.assertIn(part, text)


class ToolTest(unittest.TestCase):
    def test_tools_are_registered(self):
        for name in ("mission_start", "mission_status", "mission_control"):
            self.assertIn(name, registry.TOOLS)

    def test_budget_defaults_and_limits(self):
        self.assertEqual(tools_missions._budget("", ""), {"runs": 24, "steps": 960, "tokens": 1440000, "wall_s": 21600})
        self.assertEqual(tools_missions._budget("9999", "9999")["wall_s"], 720 * 3600)
        self.assertEqual(tools_missions._budget("-1", "abc")["runs"], 24)

    def test_short_goal_and_nested_missions_are_refused(self):
        self.assertIn("obiettivo", run(tools_missions.mission_start("boh")))
        token = runner.INSIDE.set("m0000000000")
        try:
            reply = run(tools_missions.mission_start("Una missione abbastanza lunga"))
        finally:
            runner.INSIDE.reset(token)
        self.assertIn("non può avviarne", reply)

    def test_unknown_ids_never_touch_the_filesystem(self):
        with self.assertRaises(engine.MissionRefused):
            engine.path("../../etc/passwd")


@unittest.skipUnless(os.access(REAL_BIN, os.X_OK), "nuxiva-mission non compilato")
class DriveTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        patcher = mock.patch.dict(os.environ, {"NUXIVA_MISSION_BIN": str(REAL_BIN), "NUXIVA_MISSION_DATA": self.tmp.name})
        patcher.start()
        self.addCleanup(patcher.stop)

    def _open(self, retries: int = 2) -> str:
        spec = {"goal": "Lanciare il sito", "budget": BUDGET, "retries": retries,
                "milestones": [{"title": "Bozza", "criteria": ["menu"]}, {"title": "Coda", "criteria": ["richiesta"]}]}
        reply = run(engine.call({"op": "open", "spec": spec, "now_s": engine.now()}))
        engine.save("m00000000aa", {"id": "m00000000aa", "owner": "ospite", "ledger": reply["ledger"], "outputs": {}})
        return "m00000000aa"

    def _drive(self, scores: list[int]):
        verdicts = iter({"score": s, "missing": [] if s >= 70 else ["menu"], "note": f"voto {s}"} for s in scores)
        execute = mock.AsyncMock(return_value=("fatto", [{"tool": "build_site", "result": "ok"}]))
        judge = mock.AsyncMock(side_effect=lambda *a: next(verdicts))
        with mock.patch.object(runner, "_execute", execute), mock.patch.object(mission_plan, "judge", judge):
            return run(runner.drive(self._open(), lambda *a: None)), execute

    def test_mission_completes_after_judged_retry(self):
        outcome, execute = self._drive([40, 90, 80])
        self.assertEqual(outcome["result"]["status"], "done")
        self.assertEqual(execute.await_count, 3)
        brief = mission_plan.brief("Lanciare il sito", execute.await_args_list[1].args[1])
        self.assertIn("menu", brief)
        record = engine.load("m00000000aa")
        self.assertEqual(record["ledger"]["spent"]["runs"], 3)
        self.assertIn("Missione completata", runner.summary(record))
        self.assertEqual(oct(Path(self.tmp.name, "m00000000aa.json").stat().st_mode & 0o777), "0o600")

    def test_mission_escalates_when_judge_keeps_refusing(self):
        outcome, execute = self._drive([10, 20, 30])
        self.assertEqual(outcome["result"]["status"], "escalated")
        self.assertEqual(execute.await_count, 3)
        self.assertIn("tua decisione", outcome["summary"])

    def test_stop_and_status_are_owner_scoped(self):
        mission_id = self._open()
        self.assertIn("fermata", run(tools_missions.mission_control(mission_id, "stop", "basta")))
        self.assertIn("annullata", run(tools_missions.mission_status(mission_id)))
        self.assertIn("conclusa", run(tools_missions.mission_control(mission_id, "resume")))
        record = engine.load(mission_id)
        record["owner"] = "altro"
        engine.save(mission_id, record)
        self.assertIn("Non trovo", run(tools_missions.mission_status(mission_id)))
