import asyncio
import unittest
from unittest import mock

from agenti.actions import router as actions_router
from agenti.agent import commands as agent_cmd
from agenti.chat import assistant
from agenti.home_assistant.home import brain as home_brain
from agenti.understanding import router as understanding_router


class ChatAmbiguityFastFailTest(unittest.TestCase):
    def test_unrouted_ambiguous_request_fails_fast_without_calling_agent(self):
        called = {"agent": False, "core": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Risposta agente", {"mode": "face"}

        async def fake_core_call(_text):
            called["core"] = True
            return {"speech_output": "Non ho la possibilità di comprendere questa richiesta.", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)), \
             mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant.handle("a Cendilette Veletta", fake_core_call, {"lang": "it"}))

        self.assertFalse(called["agent"])
        self.assertTrue(called["core"])
        self.assertEqual(result["reply"], "Non ho capito la richiesta. Puoi ripetere?")
        self.assertEqual(result["ui"]["mode"], "face")

    def test_unrouted_request_does_not_call_agent_even_if_grounding_requests_lookup(self):
        called = {"agent": False, "core": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Risposta agente", {"mode": "face"}

        async def fake_core_call(_text):
            called["core"] = True
            return {"speech_output": "Non capisco cosa intendi.", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)), \
             mock.patch("agenti.agent.grounding.needs_lookup", mock.AsyncMock(return_value=True)), \
             mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant.handle("a Cendilette Veletta", fake_core_call, {"lang": "it"}))

        self.assertFalse(called["agent"])
        self.assertTrue(called["core"])
        self.assertEqual(result["reply"], "Non ho capito la richiesta. Puoi ripetere?")

    def test_long_answer_mentioning_a_refusal_phrase_is_kept(self):
        answer = ("Il Colosseo fu inaugurato nell'anno 80 dopo Cristo sotto Tito. Non posso dirti con certezza il numero esatto di "
                  "spettatori, ma le stime parlano di cinquantamila persone, con gradinate divise per classi sociali e un sistema "
                  "di uscite che permetteva di svuotarlo in pochi minuti.")

        async def fake_core_call(_text):
            return {"speech_output": answer, "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)):
            result = asyncio.run(assistant.handle("parlami del Colosseo", fake_core_call, {"lang": "it"}))

        self.assertEqual(result["reply"], answer)

    def test_unrouted_conversational_request_returns_model_answer_when_not_refused(self):
        called = {"agent": False, "core": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Risposta agente", {"mode": "face"}

        async def fake_core_call(_text):
            called["core"] = True
            return {"speech_output": "Dante Alighieri è stato un sommo poeta fiorentino.", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)), \
             mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant.handle("Chi era Dante Alighieri?", fake_core_call, {"lang": "it"}))

        self.assertFalse(called["agent"])
        self.assertTrue(called["core"])
        self.assertEqual(result["reply"], "Dante Alighieri è stato un sommo poeta fiorentino.")

    def test_explicit_weak_tool_command_is_not_treated_as_unrouted(self):
        called = {"agent": False, "core": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Archivio compresso con successo.", {"mode": "face"}

        async def fake_core_call(_text):
            called["core"] = True
            return {"speech_output": "Non posso comprimere archivi.", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)), \
             mock.patch.object(actions_router, "handle", mock.AsyncMock(return_value=None)), \
             mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant.handle("comprimi l'archivio documenti", fake_core_call, {"lang": "it"}))

        self.assertTrue(called["agent"])
        self.assertFalse(called["core"])
        self.assertEqual(result["reply"], "Archivio compresso con successo.")

    def test_empty_model_reply_on_unrouted_request_triggers_clarification(self):
        async def fake_core_call(_text):
            return {"speech_output": "   ", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True), \
             mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())), \
             mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)):
            result = asyncio.run(assistant.handle("a Cendilette Veletta", fake_core_call, {"lang": "it"}))

        self.assertEqual(result["reply"], "Non ho capito la richiesta. Puoi ripetere?")


    def test_ceo_specialist_choice_lets_the_tool_agent_try(self):
        called = {"agent": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Timer di 5 minuti impostato.", {"mode": "face"}

        async def fake_core_call(_text):
            return {"speech_output": "Non posso impostare timer.", "agent_id": "core_mock"}

        with mock.patch.object(understanding_router, "enabled", return_value=True),              mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())),              mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(actions_router, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant._route("metti un timer di 5 minuti", fake_core_call, {"lang": "it"},
                                                  mock.AsyncMock(return_value="tasks")))

        self.assertTrue(called["agent"])
        self.assertEqual(result["reply"], "Timer di 5 minuti impostato.")

    def test_hint_marks_confident_non_connector_specialists(self):
        decision = mock.Mock(conversational=False, reasoned=False, confidence=0.9)
        decision.primary_agent.id = "specialista_senza_connettore"
        self.assertEqual(assistant._hint(decision), assistant.SPECIALIST + "specialista_senza_connettore")
        decision.primary_agent.id = "music"
        self.assertEqual(assistant._hint(decision), "music")
        decision.primary_agent.id = "specialista_senza_connettore"
        decision.conversational = True
        self.assertEqual(assistant._hint(decision), "")
        decision.conversational, decision.confidence = False, 0.5
        self.assertEqual(assistant._hint(decision), "")


    def test_ceo_specialist_goes_straight_to_the_tool_agent(self):
        from agenti.chat import context as request_context
        called = {"agent": False, "core": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Promemoria salvato per domani alle 10.", {"mode": "face"}

        async def fake_core_call(_text):
            called["core"] = True
            return {"speech_output": "Il promemoria non risulta impostato.", "agent_id": "core_mock"}

        async def scenario():
            request_context.specialist.set("tasks")
            return await assistant._converse("ricordami di chiamare Marco domani alle 10", fake_core_call)

        with mock.patch.object(agent_cmd, "answer", fake_agent_answer),              mock.patch.object(assistant, "_delegate", mock.AsyncMock(return_value=None)):
            agent, speech, _ = asyncio.run(scenario())
        self.assertTrue(called["agent"])
        self.assertFalse(called["core"])
        self.assertEqual(speech, "Promemoria salvato per domani alle 10.")


    def test_ceo_guess_on_a_forbidden_connector_does_not_block_other_routes(self):
        from agenti.authz import gate
        called = {"agent": False}

        async def fake_agent_answer(_text):
            called["agent"] = True
            return "Mappa di Roma mostrata.", {"mode": "focus"}

        async def fake_core_call(_text):
            return {"speech_output": "Non posso mostrare mappe.", "agent_id": "core_mock"}

        denied = mock.Mock(allowed=False)
        with mock.patch.object(understanding_router, "enabled", return_value=True),              mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())),              mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(actions_router, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(gate, "connector", side_effect=lambda name: denied if name == "maps" else mock.Mock(allowed=True)),              mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant._route("fammi vedere la mappa di Roma", fake_core_call, {"lang": "it"},
                                                  mock.AsyncMock(return_value="maps")))
        self.assertNotEqual(result.get("intent"), "authz")
        self.assertTrue(called["agent"])

    def test_forbidden_connector_claimed_by_understanding_is_still_refused(self):
        from agenti.authz import gate
        denied = mock.Mock(allowed=False)
        decision = understanding_router.Decision(order=[("maps", 0.95)])
        with mock.patch.object(understanding_router, "enabled", return_value=True),              mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=decision)),              mock.patch.object(gate, "connector", return_value=denied),              mock.patch.object(gate, "refusal", return_value="Non posso farlo."):
            result = asyncio.run(assistant._route("quanto ci metto ad andare al lavoro", mock.AsyncMock(), {"lang": "it"},
                                                  mock.AsyncMock(return_value="maps")))
        self.assertEqual(result["intent"], "authz")


    def test_generalist_fallback_of_the_ceo_is_not_a_specialist(self):
        for generalist in ("chat", "agent"):
            decision = mock.Mock(conversational=False, reasoned=False, confidence=1.0)
            decision.primary_agent.id = generalist
            self.assertEqual(assistant._hint(decision), "", generalist)

    def test_follow_up_questions_are_not_sent_to_experts_without_the_conversation(self):
        from agenti.chat.fastlane import lane
        from agenti.team.ceo import ceo
        with mock.patch.object(lane, "_earlier", return_value=["il mio cane si chiama Rex"]),              mock.patch.object(ceo, "pick_expert") as pick:
            self.assertIsNone(asyncio.run(assistant._delegate("come si chiama il mio cane?")))
        pick.assert_not_called()


    def test_intent_of_a_forbidden_connector_that_does_not_claim_the_text_is_skipped(self):
        from agenti.authz import gate

        async def fake_agent_answer(_text):
            return "Promemoria salvato.", {"mode": "face"}

        async def fake_core_call(_text):
            return {"speech_output": "Non posso farlo.", "agent_id": "core_mock"}

        denied = mock.Mock(allowed=False)
        with mock.patch.object(assistant, "detect_intent", return_value="gservices"),              mock.patch.object(assistant.CLAIMS, "claiming", return_value=[]),              mock.patch.object(understanding_router, "enabled", return_value=True),              mock.patch.object(understanding_router, "route", mock.AsyncMock(return_value=understanding_router.Decision())),              mock.patch.object(home_brain, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(actions_router, "handle", mock.AsyncMock(return_value=None)),              mock.patch.object(gate, "connector", side_effect=lambda name: denied if name == "gservices" else mock.Mock(allowed=True)),              mock.patch.object(agent_cmd, "answer", fake_agent_answer):
            result = asyncio.run(assistant._route("ricordami di bere acqua tra 10 minuti", fake_core_call, {"lang": "it"}))
        self.assertNotEqual(result.get("intent"), "authz")


if __name__ == "__main__":
    unittest.main()
