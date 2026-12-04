import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import native_core

from agenti.reasoning import act, mission, models, sources, state, traces

GOAL = {"intent": "get_weather", "language": "it", "effects": ["read"],
        "entities": [{"role": "city", "ty": "text", "value": "Roma", "source": "user"}], "confidence_bps": 9300}


def plan(capability):
    return json.dumps({"steps": [{"id": "forecast", "capability": capability, "args": {"city": {"from": "entity", "role": "city"}}}]})


def contract(name):
    return {"id": name, "version": 1, "origin": "local", "summary": "Meteo di una città", "inputs": [{"name": "city", "ty": "text", "required": True}],
            "output": "text", "effects": ["read"], "reversible": True, "min_role": "guest", "nodes": ["server"]}


DOC = {"schema": 1, "capabilities": [contract("weather"), contract("weather2"),
       {**contract("chat.answer"), "inputs": [{"name": "question", "ty": "text", "required": True}], "summary": "Risposta"}]}
NATIVE = native_core.symbol("RustReasonEngine") is not None


CONTRACT = {"max_steps": 2, "wall_ms": 60000, "effects": ["read"], "scope": [],
            "criteria": [{"capability": "weather", "proof": "verified"}]}


@unittest.skipUnless(NATIVE, "nuxiva_native non disponibile")
class MissionTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        root = Path(self.temp.name)
        patches = [mock.patch.object(state, "ROOT", root), mock.patch.object(state, "KEY", root / "reasoning.key"),
                   mock.patch.object(state, "JOURNAL", root / "journal"), mock.patch.object(state, "LEDGER", root / "ledger.json"),
                   mock.patch.object(state, "SWITCH", root / "switch.json"), mock.patch.object(state, "CONFIG", root / "config.json"),
                   mock.patch.object(mission, "PATH", root / "mission.json"),
                   mock.patch.object(sources, "build", lambda: DOC), mock.patch.object(models, "understand", self.understand),
                   mock.patch.object(models, "plan", self.plan)]
        for p in patches:
            p.start()
            self.addCleanup(p.stop)
        state.reload()
        sources._last.update({"at": 0.0, "fingerprint": ""})
        self.addCleanup(state.reload)
        self.addCleanup(self.temp.cleanup)
        state.engine().set_mode("active", True, state.now_ms())
        self.calls = []

    async def understand(self, request, privacy=""):
        return json.dumps(GOAL), 10

    async def plan(self, request, privacy=""):
        return plan("weather"), 20

    async def dispatch(self, capability, args):
        self.calls.append(capability)
        return json.dumps({"ok": True, "output": "Sole", "evidence": "unverified"})

    async def test_without_a_contract_nothing_changes(self):
        with mock.patch("agenti.reasoning.invoker.Invoker.dispatch", self.dispatch):
            result = await act.attempt("che tempo fa a Roma", "guest", "it")
        self.assertEqual(result["reply"].splitlines()[0], "Sole")
        self.assertIsNone(mission.load())

    async def test_invalid_contract_is_refused_and_not_stored(self):
        with self.assertRaises(ValueError):
            mission.save(json.dumps({"max_steps": 0, "wall_ms": 1, "effects": []}))
        self.assertIsNone(mission.load())

    async def test_plan_outside_the_contract_is_not_run(self):
        mission.save(json.dumps({**CONTRACT, "effects": [], "criteria": []}))
        with mock.patch("agenti.reasoning.invoker.Invoker.dispatch", self.dispatch):
            result = await act.attempt("che tempo fa a Roma", "guest", "it")
        self.assertEqual(self.calls, [])
        self.assertEqual(result["agent"], "reasoning · missione")
        self.assertIn("mission_breach", [t["kind"] for t in traces.recent(5)])

    async def test_unmet_criteria_mark_the_run_incomplete(self):
        mission.save(json.dumps(CONTRACT))
        with mock.patch("agenti.reasoning.invoker.Invoker.dispatch", self.dispatch):
            await act.attempt("che tempo fa a Roma", "guest", "it")
        self.assertIn("mission_unmet", [t["kind"] for t in traces.recent(5)])
