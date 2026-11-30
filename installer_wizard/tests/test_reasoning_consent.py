import asyncio
import json
import unittest
from unittest import mock

from agenti.authz.principal import Principal, act_as, current
from agenti.chat import context
from agenti.reasoning import act, consent, state, traces

PLAN = {"steps": [{"id": "send", "capability": "email.send", "args": {}}]}


class FakeEngine:
    def __init__(self):
        self.approved: set[str] = set()
        self.decisions: list[tuple[str, str, bool]] = []
        self.runs: list[str | None] = []

    def execute(self, goal, text, role, plan, journal, key, invoker, who, now):
        self.runs.append(who)
        if "c1" in self.approved:
            return json.dumps({"complete": True, "unverified": [], "awaiting": [],
                               "steps": [{"step": "send", "status": "done", "output": "Email inviata"}]})
        return json.dumps({"complete": False, "unverified": [], "awaiting": [{"step": "send", "consent": "c1"}],
                           "steps": [{"step": "send", "status": "awaiting_consent", "output": None}]})

    def consent_decide(self, consent_id, who, approve, now):
        asker = json.loads(who)
        self.decisions.append((consent_id, asker["voice"], approve))
        if asker["voice"] != "nunzio":
            raise ValueError("consent.mismatch")
        if approve:
            self.approved.add(consent_id)


class ConsentFlowTests(unittest.TestCase):
    def setUp(self):
        consent.clear()
        self.addCleanup(consent.clear)
        self.engine = FakeEngine()
        for patch in (mock.patch.object(state, "engine", lambda: self.engine), mock.patch.object(state, "journal_dir", lambda: "/tmp"),
                      mock.patch.object(state, "key", lambda: b"k" * 32)):
            patch.start()
            self.addCleanup(patch.stop)
        token = act_as(Principal(slug="nunzio", role="owner"))
        self.addCleanup(current.reset, token)
        self.speaker("nunzio")
        self.row = {"goal": "{}", "text": "manda la mail", "role": "owner", "lang": "it", "plan": PLAN, "public": {}}

    def speaker(self, voice):
        context.device.set("kiosk")
        context.voice.set(voice)

    def start(self):
        async def go():
            report, invoker = await act._run(self.row)
            return act._answer(report, invoker, self.row, 0.0)
        return asyncio.run(go())

    def test_the_plan_asks_then_runs_after_the_same_speaker_says_yes(self):
        asked = self.start()
        self.assertEqual(asked["reply"], traces.message("confirm", "it").format(actions="email.send"))
        self.assertIn('"voice": "nunzio"', self.engine.runs[0])
        done = asyncio.run(act.answer_pending("sì, procedi"))
        self.assertEqual(done["reply"], "Email inviata")
        self.assertEqual(self.engine.decisions, [("c1", "nunzio", True)])
        self.assertIsNone(consent.waiting())

    def test_no_cancels_and_unrelated_text_drops_the_request(self):
        self.start()
        self.assertEqual(asyncio.run(act.answer_pending("no"))["reply"], traces.message("cancelled", "it"))
        self.assertEqual(self.engine.decisions[-1], ("c1", "nunzio", False))
        self.start()
        self.assertIsNone(asyncio.run(act.answer_pending("che tempo fa?")))
        self.assertEqual(self.engine.decisions[-1], ("c1", "nunzio", False))
        self.assertIsNone(consent.waiting())

    def test_another_speaker_on_the_same_device_cannot_confirm(self):
        self.start()
        self.speaker("ospite")
        self.assertIsNone(asyncio.run(act.answer_pending("sì")))
        self.speaker("nunzio")
        self.assertIsNotNone(consent.waiting())

    def test_without_a_known_person_nothing_can_be_confirmed(self):
        token = act_as(Principal(slug="", role="guest"))
        self.addCleanup(current.reset, token)
        self.assertIsNone(consent.who())
        self.assertEqual(consent.decide({"consents": ["c1"]}, True), ["c1"])

    def test_requests_expire(self):
        consent.hold({"consents": ["c9"]}, now=0.0)
        self.assertIsNone(consent.waiting(now=consent.TTL + 1))


if __name__ == "__main__":
    unittest.main()
