import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

import native_core

from agenti.reasoning import act, models, sources, state, traces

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


@unittest.skipUnless(NATIVE, "nuxiva_native non disponibile")
class ReplanTests(unittest.IsolatedAsyncioTestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        root = Path(self.temp.name)
        patches = [mock.patch.object(state, "ROOT", root), mock.patch.object(state, "KEY", root / "reasoning.key"),
                   mock.patch.object(state, "JOURNAL", root / "journal"), mock.patch.object(state, "LEDGER", root / "ledger.json"),
                   mock.patch.object(state, "SWITCH", root / "switch.json"), mock.patch.object(state, "CONFIG", root / "config.json"),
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
        self.plans = []
        self.calls = []

    async def understand(self, request, privacy=""):
        return json.dumps(GOAL), 10

    async def plan(self, request, privacy=""):
        return self.plans.pop(0), 20

    def dispatcher(self, working):
        async def dispatch(self_, capability, args):
            self.calls.append(capability)
            if capability in working:
                return json.dumps({"ok": True, "output": f"Sole a {args['city']}"})
            return json.dumps({"ok": False, "failure": "permanent"})
        return dispatch

    async def test_a_failed_read_is_replanned_with_another_capability(self):
        self.plans = [plan("weather"), plan("weather2")]
        with mock.patch("agenti.reasoning.invoker.Invoker.dispatch", self.dispatcher({"weather2"})):
            result = await act.attempt("che tempo fa a Roma", "guest", "it")
        self.assertEqual(result["reply"], "Sole a Roma")
        self.assertEqual(self.calls, ["weather", "weather2"])
        self.assertIn("replan", [t["kind"] for t in traces.recent(5)])

    async def test_replanning_is_bounded(self):
        self.plans = [plan("weather")] * 4
        with mock.patch("agenti.reasoning.invoker.Invoker.dispatch", self.dispatcher(set())):
            result = await act.attempt("che tempo fa a Roma", "guest", "it")
        self.assertIsNone(result)
        self.assertLessEqual(len(self.calls), 1 + act.MAX_ROUNDS)
