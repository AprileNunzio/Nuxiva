import asyncio
import unittest
from unittest import mock

from agenti.brain import llm
from agenti.brain.llm import BrainUnavailable
from agenti.cloud.client import Reply
from agenti.chat import assistant, streaming
from agenti.chat.fastlane import gate, lane


class GateTest(unittest.TestCase):
    def test_standalone_general_questions_are_eligible(self):
        for text in (
            "qual è la capitale della Francia?",
            "chi ha scritto la Divina Commedia?",
            "quanti giorni ha febbraio?",
            "cos'è un buco nero?",
            "in che anno è caduto il muro di Berlino?",
            "cosa significa la parola effimero?",
            "come si dice grazie in inglese?",
            "who wrote Hamlet?",
        ):
            self.assertTrue(gate.standalone_question(text), text)

    def test_commands_and_personal_requests_are_not_eligible(self):
        for text in (
            "accendi la luce del salotto",
            "che tempo fa domani a Roma?",
            "leggimi le ultime email",
            "qual è il mio compleanno?",
            "chi c'è alla porta?",
            "quanto costa questo?",
            "e la Spagna?",
            "chi è lui?",
            "metti la musica",
            "turn on the lights",
            "quando suona la sveglia?",
        ):
            self.assertFalse(gate.standalone_question(text), text)

    def test_deep_or_long_questions_are_not_eligible(self):
        self.assertFalse(gate.standalone_question("spiegami perché il cielo è blu"))
        self.assertFalse(gate.standalone_question("qual è la differenza tra un virus e un batterio dal punto di vista medico"))
        self.assertFalse(gate.standalone_question(""))

    def test_switch_turns_the_lane_off(self):
        with mock.patch.dict("os.environ", {"NUXIVA_FAST_LANE": "0"}):
            self.assertFalse(gate.enabled())
        with mock.patch.dict("os.environ", {"NUXIVA_FAST_LANE": "1"}):
            self.assertTrue(gate.enabled())


class Claims:
    def __init__(self, hits):
        self.hits = hits

    def claiming(self, _text):
        return self.hits


class LaneTest(unittest.TestCase):
    def test_connector_claims_veto_the_lane(self):
        self.assertTrue(lane.eligible("chi ha scritto la Divina Commedia?", Claims([])))
        self.assertFalse(lane.eligible("chi ha scritto la Divina Commedia?", Claims(["music"])))

    def test_answer_streams_tokens_and_marks_the_reply(self):
        async def fake(text, **kwargs):
            kwargs["on_token"]("Dante")
            return "Dante Alighieri."

        async def go():
            queue: asyncio.Queue = asyncio.Queue()
            marker = streaming.sink.set(queue)
            try:
                with mock.patch.object(lane, "generate", fake):
                    result = await lane.answer("chi ha scritto la Divina Commedia?", "it", 0.0)
            finally:
                streaming.sink.reset(marker)
            return result, [queue.get_nowait() for _ in range(queue.qsize())]

        result, events = asyncio.run(go())
        self.assertEqual(result["reply"], "Dante Alighieri.")
        self.assertTrue(result["fast_lane"])
        self.assertEqual(result["agent"], lane.AGENT)
        self.assertIn("Dante", [e.get("t") for e in events if e["type"] == "token"])

    def test_unavailable_brain_returns_none_so_the_full_path_runs(self):
        async def broken(*args, **kwargs):
            raise BrainUnavailable("down")

        with mock.patch.object(lane, "generate", broken):
            self.assertIsNone(asyncio.run(lane.answer("chi ha scritto la Divina Commedia?", "it", 0.0)))

    def test_handle_uses_the_lane_and_skips_routing(self):
        async def fake(text, **kwargs):
            return "Parigi."

        async def core(_query):
            raise AssertionError("il percorso completo non deve partire")

        with mock.patch.object(lane, "generate", fake):
            result = asyncio.run(assistant.handle("qual è la capitale della Francia?", core, {"lang": "it"}))
        self.assertEqual(result["agent"], lane.AGENT)

    def test_handle_falls_back_when_the_lane_fails(self):
        async def broken(*args, **kwargs):
            raise BrainUnavailable("down")

        async def core(_query):
            return {"speech_output": "Parigi.", "agent_id": "core_mock"}

        with mock.patch.object(lane, "generate", broken):
            result = asyncio.run(assistant.handle("qual è la capitale della Francia?", core, {"lang": "it"}))
        self.assertNotEqual(result.get("agent"), lane.AGENT)

    def test_handle_skips_the_lane_for_commands(self):
        called = []

        async def fake(*args, **kwargs):
            called.append(1)
            return "x"

        async def core(_query):
            return {"speech_output": "ok", "agent_id": "core_mock"}

        with mock.patch.object(lane, "generate", fake):
            asyncio.run(assistant.handle("accendi la luce del salotto", core, {"lang": "it"}))
        self.assertEqual(called, [])


class GenerateStreamingTest(unittest.TestCase):
    def run_generate(self, on_token):
        seen = {"stream": 0, "plain": 0}

        async def streamed(model, messages, system, max_tokens=None, temperature=None, on_token=None):
            seen["stream"] += 1
            on_token("pa")
            on_token("rigi")
            return Reply(text="parigi", model=model, ms=1.0, tokens=2)

        async def plain(model, messages, system, max_tokens=None, temperature=None, json_mode=False):
            seen["plain"] += 1
            return Reply(text="parigi", model=model, ms=1.0, tokens=2)

        emitted = []

        class Sink:
            def token(self, text):
                emitted.append(text)

            def restart(self):
                return None

        with mock.patch.object(llm, "component_chain", new=mock.AsyncMock(return_value=[])), \
                mock.patch.object(llm, "chain", new=mock.AsyncMock(return_value=["cloud:groq/x"])), \
                mock.patch.object(llm, "is_cloud", return_value=True), \
                mock.patch.object(llm, "complete_stream", streamed), \
                mock.patch.object(llm, "complete", plain), \
                mock.patch.object(llm, "background", side_effect=lambda coro: coro.close()), \
                mock.patch.object(llm, "touch"), \
                llm.token_sink.feeding(Sink()):
            text = asyncio.run(llm.generate("ciao", govern=False, kind="chat", on_token=on_token))
        return text, seen, emitted

    def test_on_token_switches_cloud_calls_to_streaming(self):
        got = []
        text, seen, emitted = self.run_generate(got.append)
        self.assertEqual(text, "parigi")
        self.assertEqual(seen, {"stream": 1, "plain": 0})
        self.assertEqual(got, ["pa", "rigi"])
        self.assertEqual(emitted, [])

    def test_without_on_token_the_plain_call_is_kept(self):
        text, seen, emitted = self.run_generate(None)
        self.assertEqual(seen, {"stream": 0, "plain": 1})
        self.assertEqual(emitted, ["parigi"])


if __name__ == "__main__":
    unittest.main()
