import asyncio
import unittest
from unittest import mock

from agenti.brain import llm
from agenti.brain.llm import BrainUnavailable
from agenti.cloud.client import Reply
from agenti.chat import assistant, streaming
from agenti.chat.fastlane import gate, lane, track


class GateTest(unittest.TestCase):
    def test_short_single_sentences_pass_in_any_script(self):
        for text in (
            "qual è la capitale della Francia?",
            "who wrote Hamlet?",
            "Столица Франции?",
            "ما هي عاصمة فرنسا؟",
            "法国的首都是哪里？",
            "फ्रांस की राजधानी क्या है?",
        ):
            self.assertTrue(gate.standalone_question(text), text)

    def test_long_or_multi_sentence_input_is_not_eligible(self):
        self.assertFalse(gate.standalone_question(""))
        self.assertFalse(gate.standalone_question("qual è la differenza tra un virus e un batterio dal punto di vista medico"))
        self.assertFalse(gate.standalone_question("Ho una domanda. Qual è la capitale?"))
        self.assertFalse(gate.standalone_question("日本の首都はどこですか？東京の人口はどれくらいですか？"))

    def test_commands_and_statements_never_take_the_lane(self):
        for text in ("metti un timer di 3 minuti", "il mio cane si chiama Rex", "ciao", "turn on the lights"):
            self.assertFalse(gate.standalone_question(text), text)

    def test_questions_about_the_ongoing_dialogue_leave_the_lane(self):
        earlier = ["il mio cane si chiama Rex", "Che bel nome per un cane."]
        self.assertTrue(gate.follows_dialogue("come si chiama il mio cane?", earlier))
        self.assertFalse(gate.follows_dialogue("qual è la capitale del Giappone?", earlier))
        self.assertTrue(gate.follows_dialogue("我的狗叫什么名字？", ["我的狗叫雷克斯"]))
        with mock.patch.object(lane, "_earlier", return_value=earlier),                 mock.patch.object(gate, "enabled", return_value=True),                 mock.patch.object(track, "worthwhile", return_value=True):
            claims = mock.Mock(claiming=mock.Mock(return_value=[]))
            self.assertFalse(lane.eligible("come si chiama il mio cane?", claims))

    def test_limit_is_tunable(self):
        text = "one two three four five six seven eight"
        with mock.patch.dict("os.environ", {"NUXIVA_FAST_LANE_UNITS": "4"}):
            self.assertFalse(gate.standalone_question(text))
        with mock.patch.dict("os.environ", {"NUXIVA_FAST_LANE_UNITS": "boh"}):
            self.assertEqual(gate.limit(), gate.DEFAULT_UNITS)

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
    def setUp(self):
        track.reset()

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

    def test_model_escalation_hides_the_marker_and_falls_back(self):
        async def fake(text, **kwargs):
            kwargs["on_token"]("ESCA")
            kwargs["on_token"]("LATE")
            return "ESCALATE"

        async def go():
            queue: asyncio.Queue = asyncio.Queue()
            marker = streaming.sink.set(queue)
            try:
                with mock.patch.object(lane, "generate", fake):
                    result = await lane.answer("qual è il mio compleanno?", "it", 0.0)
            finally:
                streaming.sink.reset(marker)
            return result, [queue.get_nowait() for _ in range(queue.qsize())]

        result, events = asyncio.run(go())
        self.assertIsNone(result)
        self.assertEqual([e for e in events if e["type"] == "token"], [])

    def test_frequent_escalations_switch_the_lane_off(self):
        for _ in range(track.MIN_SAMPLES + 4):
            track.record(True)
        self.assertFalse(lane.eligible("chi ha scritto Hamlet?", Claims([])))
        track.reset()
        self.assertTrue(lane.eligible("chi ha scritto Hamlet?", Claims([])))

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

    def test_handle_hands_commands_back_to_the_full_path(self):
        async def fake(text, **kwargs):
            kwargs["on_token"]("ESCALATE")
            return "ESCALATE"

        async def core(_query):
            return {"speech_output": "ok", "agent_id": "core_mock"}

        with mock.patch.object(lane, "generate", fake):
            result = asyncio.run(assistant.handle("accendi la luce del salotto", core, {"lang": "it"}))
        self.assertNotEqual(result.get("agent"), lane.AGENT)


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
