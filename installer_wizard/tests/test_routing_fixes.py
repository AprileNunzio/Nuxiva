import asyncio
import unittest
from unittest import mock

from agenti.agent.agent import Agent
from agenti.chat import assistant
from agenti.chat.multitask import service as multitask_service
from agenti.chat.skills import weather


class RoutingFixesTest(unittest.TestCase):
    def test_timer_with_expert_keyword_uses_tool_agent_before_expert(self):
        called = {"agent": False, "expert": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Timer avviato.", {"mode": "face"}

        async def fake_delegate(_text):
            called["expert"] = True
            return "esperto · collaudo", "sbagliato", {"mode": "face"}

        with mock.patch("agenti.agent.commands.answer", fake_agent_answer), \
                mock.patch("agenti.agent.commands.enabled", return_value=True), \
                mock.patch.object(assistant, "_delegate", fake_delegate), \
                mock.patch("agenti.chat.threads.recalls", return_value=False):
            agent_name, reply, _ = asyncio.run(
                assistant._converse("Imposta un timer di 2 minuti chiamato prova collaudo", mock.AsyncMock())
            )
        self.assertEqual(agent_name, "agente · strumenti")
        self.assertEqual(reply, "Timer avviato.")
        self.assertTrue(called["agent"])
        self.assertFalse(called["expert"])

    def test_multitask_skips_splitting_agency_engineering_project(self):
        goal = "Progetta un braccio robotico a 4 assi dalla progettazione meccanica all'impianto elettrico fino al codice di controllo"
        with mock.patch.object(multitask_service.engine, "enabled", return_value=True), \
                mock.patch.object(multitask_service.engine, "assess") as assess:
            plan = asyncio.run(multitask_service.plan_for(goal, "it"))
        self.assertIsNone(plan)
        assess.assert_not_called()

    def test_agent_hints_owned_tools_when_llm_calls_agent_id(self):
        ag = Agent()
        moves = iter([
            {"tool": "app_freecad", "args": {"subject": "ingranaggio"}},
            {"answer": "Fatto, signore."},
        ])

        async def fake_decide(_req, _steps, _box):
            return next(moves)

        fake_tools = [{"name": "freecad_run", "agent": "app_freecad", "description": "CAD FreeCAD", "args": {}, "full_only": False}]
        with mock.patch.object(ag, "_decide", fake_decide), \
                mock.patch("agenti.agent.registry.available", return_value=fake_tools), \
                mock.patch("agenti.authz.gate.within_role", return_value=True):
            asyncio.run(ag.run("Usa il CAD per creare un ingranaggio"))
        self.assertEqual(len(ag.last_steps), 1)
        self.assertIn("freecad_run", ag.last_steps[0]["result"])
        self.assertIn("agente", ag.last_steps[0]["result"])

    def test_weather_warnings_deduplicates_color_and_alert_word(self):
        report = {"alerts": [{"level": "yellow", "event": "Giallo vento allerta", "area": "Campania"}], "insights": []}
        self.assertEqual(weather._warnings(report, 1), "Attenzione: allerta gialla vento per Campania. ")

    def test_handle_cancels_slow_ceo_planning_when_route_does_not_use_hint(self):
        cancelled = {"flag": False}

        async def slow_decide(_text, _ctx):
            try:
                await asyncio.sleep(30)
            except asyncio.CancelledError:
                cancelled["flag"] = True
                raise

        async def fast_route(_text, _core, _lang, _hint):
            await asyncio.sleep(0)
            return {"reply": "Ricevuto", "ui": {"mode": "face"}, "intent": "agency", "agent": "agency", "elapsed_ms": 5}

        fake_decision = mock.Mock(delegation_plan="agency")
        with mock.patch("agenti.reasoning.act.answer_pending", mock.AsyncMock(return_value=None)), \
                mock.patch("agenti.reasoning.act.active", return_value=False), \
                mock.patch("agenti.hands.holo.commands.answer", mock.AsyncMock(return_value=None)), \
                mock.patch("agenti.particles.show.answer_visual", mock.AsyncMock(return_value=None)), \
                mock.patch("agenti.chat.fastlane.lane.eligible", return_value=False), \
                mock.patch("agenti.team.ceo.ceo.decide", slow_decide), \
                mock.patch("agenti.team.ceo.ceo.analyze_request", return_value=fake_decision), \
                mock.patch("agenti.team.ceo.ceo.synthesize", side_effect=lambda _d, r: r), \
                mock.patch("agenti.reasoning.shadow.schedule"), \
                mock.patch.object(assistant, "_route", fast_route):
            async def run_case():
                res = await assistant._handle("Crea un sito web moderno", mock.AsyncMock(), {"lang": "it"})
                await asyncio.sleep(0)
                return res
            out = asyncio.run(run_case())
        self.assertEqual(out["intent"], "agency")
        self.assertTrue(cancelled["flag"])

    def test_lan_server_model_uses_priority_scheduler(self):
        from agenti.brain import llm, scope
        used_scheduler = {"called": False}

        async def fake_run(factory):
            used_scheduler["called"] = True
            return await factory()

        fake_reply = mock.Mock(text="ok")
        with mock.patch.object(llm, "component_chain", mock.AsyncMock(return_value=["cloud:srv-i9/qwen2.5-coder:14b"])), \
                mock.patch.object(llm, "chain", mock.AsyncMock(return_value=[])), \
                mock.patch.object(llm, "is_cloud", return_value=True), \
                mock.patch.object(scope, "origin", return_value=scope.SERVER), \
                mock.patch.object(llm.scheduler, "run", fake_run), \
                mock.patch.object(llm, "complete", mock.AsyncMock(return_value=fake_reply)), \
                mock.patch.object(llm, "background"), \
                mock.patch("agenti.brain.free_router.failover_engine.configured_refs", mock.AsyncMock(return_value=None)), \
                mock.patch.object(llm.privacy_gate, "level", return_value="public"), \
                mock.patch.object(llm.privacy_gate, "screen", side_effect=lambda m, *_: m), \
                mock.patch.object(llm.privacy_gate, "served"), \
                mock.patch.object(llm.brains, "record"):
            res = asyncio.run(llm.generate("test", govern=False))
        self.assertEqual(res, "ok")
        self.assertTrue(used_scheduler["called"])


if __name__ == "__main__":
    unittest.main()
