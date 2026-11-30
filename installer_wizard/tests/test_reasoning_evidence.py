import asyncio
import json
import unittest
from unittest import mock

from agenti.agent import registry
from agenti.reasoning import act, contracts, traces
from agenti.reasoning.invoker import Invoker
from agenti.team import runner


def schema_of(name):
    return {"properties": {}, "required": []}


def report(*steps, complete=True, unverified=()):
    return {"complete": complete, "unverified": list(unverified),
            "steps": [{"step": s, "status": status, "output": out} for s, status, out in steps]}


class EvidenceContractTests(unittest.TestCase):
    def test_only_tools_with_a_check_are_verifiable(self):
        tools = [{"name": "lamp", "description": "Luce", "confirm": False, "effects": ["physical"], "verify": lambda a, r: None},
                 {"name": "note", "description": "Nota", "confirm": False, "effects": ["write"]}]
        by_id = {c["id"]: c for c in contracts.document(tools, schema_of, {}, "Conversazione")["capabilities"]}
        self.assertTrue(by_id["lamp"]["verifiable"])
        self.assertFalse(by_id["note"]["verifiable"])


class EvidenceReplyTests(unittest.TestCase):
    def test_reply_says_what_was_not_verified_or_contradicted(self):
        self.assertEqual(act._reply(report(("a", "done", "Luce accesa")), None, "it"), "Luce accesa")
        unchecked = act._reply(report(("a", "done", "Nota salvata"), unverified=["a"]), None, "it")
        self.assertEqual(unchecked, f"Nota salvata\n{traces.message('unverified', 'it')}")
        denied = act._reply(report(("a", "contradicted", None), complete=False), None, "en")
        self.assertEqual(denied, f"{traces.message('contradicted', 'en')}\n{traces.message('partial', 'en')}")
        for lang in ("it", "en", "fr", "es"):
            for key in ("unverified", "contradicted", "partial"):
                self.assertNotEqual(traces.message(key, lang), key)


class EvidenceInvokerTests(unittest.TestCase):
    def call(self, name, outcome):
        invoker = Invoker("accendi la luce", asyncio.new_event_loop())
        self.addCleanup(invoker.loop.close)
        tools = {name: {"verify": (lambda a, r: None) if name == "checked" else None, "confirm": False}}
        with mock.patch.dict(registry.TOOLS, tools, clear=False), \
             mock.patch.object(registry, "unrequested", lambda n: None), \
             mock.patch.object(registry, "precheck", lambda n, a: None), \
             mock.patch.object(registry, "needs_confirm", lambda n, a: False), \
             mock.patch.object(runner, "run_as", outcome):
            return json.loads(invoker.loop.run_until_complete(invoker._tool(name, {})))

    def test_evidence_follows_the_tool_check(self):
        async def fine(name, args):
            return "fatto"

        async def denied(name, args):
            raise runner.NotVerified("checked eseguito ma non confermato: spenta")

        self.assertEqual(self.call("checked", fine)["evidence"], "verified")
        self.assertEqual(self.call("plain", fine)["evidence"], "unverified")
        contradicted = self.call("checked", denied)
        self.assertTrue(contradicted["ok"])
        self.assertEqual(contradicted["evidence"], "contradicted")


if __name__ == "__main__":
    unittest.main()
