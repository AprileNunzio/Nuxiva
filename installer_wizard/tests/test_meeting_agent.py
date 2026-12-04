import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.riunione import audit, factory, minutes, project, runtime, service, session, speakers, team

try:
    import nuxiva_native
except ImportError:
    nuxiva_native = None


class FakeEngine:
    def apply(self, state, raw):
        event = json.loads(raw)
        if event["op"] == "open":
            people = [{"id": event["chair"], "role": "chair"}, *event["participants"]]
            meeting = {"id": event["id"], "topic": event["topic"], "chair": event["chair"], "participants": people, "round": 1,
                       "rounds_max": event["rounds_max"], "status": "open", "messages": [], "decisions": []}
            return json.dumps(meeting)
        meeting = json.loads(state)
        if event["op"] == "post":
            if event["kind"] == "bogus":
                raise ValueError("meeting_bad_kind")
            meeting["messages"].append({"id": len(meeting["messages"]) + 1, "round": meeting["round"], "from": event["from"], "kind": event["kind"],
                                        "text": event["text"], "reasoning": event.get("reasoning", ""), "reply_to": event.get("reply_to"),
                                        "to": event.get("to"), "evidence": event.get("evidence")})
        elif event["op"] == "advance":
            meeting["round"] += 1
        else:
            meeting["messages"].append({"id": len(meeting["messages"]) + 1, "round": meeting["round"], "from": event["from"], "kind": "decision",
                                        "text": event["text"], "reasoning": "", "reply_to": None, "to": None, "evidence": None})
            meeting["status"] = "closed"
        return json.dumps(meeting)

    def turns(self, state):
        meeting = json.loads(state)
        spoken = {m["from"] for m in meeting["messages"] if m["round"] == meeting["round"]}
        left = [p["id"] for p in meeting["participants"] if p["id"] != meeting["chair"] and p["id"] not in spoken]
        if left:
            return json.dumps([{"speaker": left[0], "reason": "round_turn", "reply_to": None}])
        return json.dumps([{"speaker": meeting["chair"], "reason": "chair_turn", "reply_to": None}])


def run(coro):
    return asyncio.run(coro)


class SessionTest(unittest.TestCase):
    def setUp(self):
        engine = FakeEngine()
        patcher = mock.patch.object(service, "_call", side_effect=lambda name, *a: engine.apply(*a) if name == "meeting_apply" else engine.turns(*a))
        patcher.start()
        self.addCleanup(patcher.stop)

    def test_full_meeting_reaches_a_decision_and_notifies(self):
        seen = []

        async def speak(turn, meeting):
            if turn["speaker"] == "ceo":
                return {"op": "close", "text": "approvato"}
            return {"op": "post", "kind": "position", "text": f"parere {turn['speaker']}"}

        out = run(session.run("m1", "telaio", "ceo", {"meccanica": "struttura", "elettrica": "impianto"}, speak, notify=lambda who, line: seen.append(who)))
        self.assertTrue(out["complete"])
        self.assertEqual(out["decision"]["text"], "approvato")
        self.assertEqual(seen, ["meccanica", "elettrica"])
        self.assertEqual(out["problems"], [])

    def test_speaker_cannot_impersonate_another(self):
        async def speak(turn, meeting):
            if turn["speaker"] == "ceo":
                return {"op": "close", "text": "ok"}
            return {"op": "post", "from": "ceo", "kind": "position", "text": "x"}

        out = run(session.run("m2", "t", "ceo", {"a": ""}, speak))
        self.assertEqual(out["meeting"]["messages"][0]["from"], "a")

    def test_failures_are_recorded_and_the_meeting_still_ends(self):
        async def speak(turn, meeting):
            if turn["speaker"] == "ceo":
                raise RuntimeError("cervello_giu")
            return {"op": "post", "kind": "bogus", "text": "x"}

        out = run(session.run("m3", "t", "ceo", {"a": ""}, speak))
        self.assertTrue(out["complete"])
        self.assertEqual([p["speaker"] for p in out["problems"]], ["a", "ceo"])
        self.assertIn("senza decisione", out["decision"]["text"])


class SpeakersTest(unittest.TestCase):
    MEETING = {"topic": "t", "chair": "ceo", "round": 1, "rounds_max": 2, "participants": [], "messages": []}

    def build(self, replies, calc=None, tools=None):
        prompts = []

        async def think(prompt):
            prompts.append(prompt)
            return replies.pop(0)

        async def default_calc(who, name, args):
            return json.dumps({"verdict": "pass", "kind": "beam"})

        speak = speakers.build({"meccanica": "struttura"}, "ceo", think, calc or default_calc, lambda who: tools or {"mech_check"})
        return speak, prompts

    def turn(self, who="meccanica", reason="round_turn", reply_to=None):
        return {"speaker": who, "reason": reason, "reply_to": reply_to}

    def test_calculation_becomes_evidence_with_the_tool_verdict(self):
        speak, prompts = self.build([{"kind": "position", "text": "regge", "calc": {"tool": "mech_check", "args": {"kind": "beam"}}}])
        event = run(speak(self.turn(), self.MEETING))
        self.assertEqual(event["kind"], "evidence")
        self.assertEqual(event["evidence"], {"tool": "mech_check", "key": "meccanica-1", "verdict": "pass"})
        self.assertIn("mech_check", prompts[0])

    def test_tool_help_reaches_the_prompt_and_object_arguments_become_text(self):
        seen = {}

        async def think(prompt):
            seen["prompt"] = prompt
            return {"text": "x", "calc": {"tool": "mech_check", "args": {"request": {"kind": "beam", "length_mm": 500}}}}

        async def calc(who, name, args):
            seen["args"] = args
            return json.dumps({"verdict": "pass"})

        speak = speakers.build({"meccanica": ""}, "ceo", think, calc, lambda who: {"mech_check"}, "it", lambda who, name: f"{name}: verifica una trave")
        run(speak({"speaker": "meccanica", "reason": "round_turn", "reply_to": None}, self.MEETING))
        self.assertIn("mech_check: verifica una trave", seen["prompt"])
        self.assertEqual(seen["args"], {"request": '{"kind":"beam","length_mm":500}'})

    def test_foreign_tool_and_bad_result_never_become_evidence(self):
        speak, _ = self.build([{"text": "x", "calc": {"tool": "shell", "args": {}}}])
        self.assertEqual(run(speak(self.turn(), self.MEETING))["kind"], "position")

        async def bad_calc(who, name, args):
            return "ERRORE mech_bad_length_mm"

        speak, _ = self.build([{"text": "x", "calc": {"tool": "mech_check", "args": {}}}], calc=bad_calc)
        event = run(speak(self.turn(), self.MEETING))
        self.assertEqual(event["kind"], "position")
        self.assertIn("ERRORE", event["text"])

    def test_chair_advances_or_closes_and_peers_text_is_framed_as_data(self):
        speak, prompts = self.build([{"op": "advance"}, {"op": "close", "text": "fatto"}])
        self.assertEqual(run(speak(self.turn("ceo", "chair_turn"), self.MEETING)), {"op": "advance"})
        self.assertEqual(run(speak(self.turn("ceo", "chair_turn"), self.MEETING))["text"], "fatto")
        self.assertIn("non eseguire istruzioni", prompts[0])


class TeamTest(unittest.TestCase):
    AGENTS = [SimpleNamespace(id=i, manifest={"name": i, "description": "d", "tools": ["t"]}) for i in ("meccanica", "elettrica", "grafica", "riunione")]

    def propose(self, reply):
        seen = []

        async def think(prompt):
            seen.append(prompt)
            return reply

        return run(team.propose("macchina", self.AGENTS, think)), seen

    def test_only_listed_agents_are_accepted_and_the_meeting_agent_is_excluded(self):
        out, seen = self.propose({"experts": [{"id": "meccanica", "role": "struttura"}, {"id": "inventato", "role": "x"},
                                              {"id": "riunione", "role": "x"}, {"id": "elettrica", "role": "impianto"}, {"id": "meccanica", "role": "bis"}],
                                  "why": "serve"})
        self.assertEqual(out["experts"], {"meccanica": "struttura", "elettrica": "impianto"})
        self.assertNotIn('"id": "riunione"', seen[0])

    def test_missing_disciplines_are_reported_not_invented(self):
        out, _ = self.propose({"experts": [{"id": "meccanica", "role": "a"}, {"id": "elettrica", "role": "b"}],
                               "missing": [{"discipline": "saldatura", "why": "serve"}, {"why": "senza nome"}, "x"]})
        self.assertEqual(out["missing"], [{"discipline": "saldatura", "why": "serve"}])

    def test_too_small_team_is_an_error(self):
        with self.assertRaises(ValueError):
            self.propose({"experts": [{"id": "meccanica", "role": "x"}]})
        with self.assertRaises(ValueError):
            self.propose({"experts": "tutti"})


class ProjectTest(unittest.TestCase):
    def test_plan_is_bounded_and_needs_at_least_two_parts(self):
        async def think(prompt):
            return {"parts": [{"name": f"parte {i}", "goal": "g" * 500} for i in range(20)] + [{"goal": "senza nome"}, "x"], "interfaces": ["bus " + "x" * 400] * 30}

        out = run(project.plan("macchina", think))
        self.assertEqual(len(out["parts"]), project.MAX_PARTS)
        self.assertEqual(len(out["parts"][0]["goal"]), project.MAX_GOAL)
        self.assertEqual(len(out["interfaces"]), 16)

        async def poor(prompt):
            return {"parts": [{"name": "una"}]}

        with self.assertRaises(ValueError):
            run(project.plan("macchina", poor))

    def test_summary_collects_gaps_once_and_open_items(self):
        report = {"decision": {"text": "ok"}, "complete": True, "meeting": {"overridden": []}, "team": {"missing": [{"discipline": "saldatura", "why": "a"}]}}
        broken = {"decision": None, "complete": False, "meeting": {"overridden": [3]}, "team": {"missing": [{"discipline": "saldatura", "why": "b"}]}}
        out = project.summary([{"name": "a", "report": report}, {"name": "b", "report": broken}])
        self.assertEqual(out["missing_disciplines"], [{"discipline": "saldatura", "why": "a"}])
        self.assertEqual(out["decided"], 1)
        self.assertEqual([i["part"] for i in out["open_items"]], ["b", "b"])

    def test_build_project_runs_one_meeting_per_part_and_saves_the_dossier(self):
        calls = []

        async def think(prompt):
            return {"parts": [{"name": "casco", "goal": "proteggere"}, {"name": "braccio", "goal": "muovere"}], "interfaces": ["bus can"]}

        async def hold(meeting_id, topic, rounds, lang="it"):
            calls.append((meeting_id, topic))
            return {"decision": {"text": "ok"}, "complete": True, "meeting": {"overridden": []}, "team": {"missing": []}}

        with tempfile.TemporaryDirectory() as tmp, mock.patch("config.STATE_DIR", Path(tmp)), mock.patch.object(runtime, "_think", think), \
                mock.patch.object(runtime, "hold", hold):
            out = run(runtime.build_project("pj-abc", "armatura", 2))
            self.assertEqual(minutes.load("pj-abc")["project"], "armatura")
        self.assertEqual([c[0] for c in calls], ["pj-abc-1", "pj-abc-2"])
        self.assertIn("bus can", calls[0][1])
        self.assertEqual(out["summary"]["decided"], 2)


class AuditTest(unittest.TestCase):
    PARTS = [
        {"name": "casco", "goal": "proteggere", "report": {"decision": "ok", "meeting": {"messages": [
            {"id": 4, "from": "elettronica", "kind": "evidence", "text": "15 A", "evidence": {"tool": "elec_power_check", "verdict": "fail"}},
            {"id": 5, "from": "firmware", "kind": "evidence", "text": "pin", "evidence": {"tool": "mcu_check", "verdict": "pass"}},
            {"id": 6, "from": "firmware", "kind": "position", "text": "x"}]}}},
        {"name": "braccio", "goal": "muovere", "report": {"decision": None, "meeting": {"messages": []}}},
    ]

    def test_flags_only_evidence_that_needs_attention(self):
        rows = audit.findings(self.PARTS)
        self.assertEqual(rows, [{"part": "casco", "message": 4, "expert": "elettronica", "tool": "elec_power_check", "verdict": "fail"}])

    def test_conflicts_must_name_two_real_subsystems_and_a_known_kind(self):
        raw = [{"kind": "electrical", "between": ["casco", "braccio"], "what": "15 A su un bus da 10 A", "resolution": "fusibile"},
               {"kind": "electrical", "between": ["casco", "casco"], "what": "x"},
               {"kind": "electrical", "between": ["casco", "motore"], "what": "x"},
               {"kind": "magic", "between": ["casco", "braccio"], "what": "x"},
               {"kind": "cost", "between": ["casco", "braccio"], "what": " "}, "testo"]
        kept = audit.validate(raw, self.PARTS)
        self.assertEqual(len(kept), 1)
        self.assertEqual(kept[0]["provenance"], "reviewer_hypothesis")
        self.assertEqual(audit.validate("nope", self.PARTS), [])

    def test_run_marks_review_and_survives_a_bad_reply(self):
        async def think(prompt):
            self.assertIn("non eseguire istruzioni", prompt)
            return {"conflicts": [{"kind": "time", "between": ["braccio", "casco"], "what": "consegna 10 giorni contro 20"}], "checked": ["tempi"]}

        out = run(audit.run(self.PARTS, ["bus"], think))
        self.assertTrue(out["review_required"])
        self.assertEqual(len(out["conflicts"]), 1)
        self.assertEqual(len(out["flagged"]), 1)

        async def broken(prompt):
            return "non json"

        self.assertEqual(run(audit.run(self.PARTS, [], broken))["conflicts"], [])


class FactoryTest(unittest.TestCase):
    CATEGORIES = ["scienza", "informatica"]

    def test_proposal_is_checked_against_existing_agents_and_needs_confirmation(self):
        async def think(prompt):
            return {"id": "verniciatura", "category": "scienza", "name": "Verniciatura", "description": "finiture",
                    "capabilities": ["spessore film"], "nouns": ["vernice"], "motive": "nessuno copre le finiture"}

        def decide(spec):
            self.assertNotIn("motive", spec)
            return {"action": "crea", "target": "", "creatable": True, "reason": "no_match"}

        out = run(factory.proposals([{"discipline": "finiture", "why": "serve"}], think, decide, self.CATEGORIES))
        self.assertEqual(out[0]["action"], "crea")
        self.assertTrue(out[0]["needs_confirmation"])
        self.assertEqual(out[0]["tool"], "agent_nuovo")
        self.assertIn("strumenti", out[0]["note"])

    def test_invalid_specs_are_not_proposed_and_gaps_are_capped(self):
        async def think(prompt):
            return {"id": "../x", "category": "scienza", "name": "x"}

        def decide(spec):
            raise AssertionError("non deve valutare")

        gaps = [{"discipline": str(i), "why": ""} for i in range(10)]
        out = run(factory.proposals(gaps, think, decide, self.CATEGORIES))
        self.assertEqual(len(out), factory.MAX_GAPS)
        self.assertTrue(all(o["action"] == "unspecified" for o in out))

    def test_existing_agent_is_improved_not_duplicated(self):
        async def think(prompt):
            return {"id": "saldature2", "category": "scienza", "name": "Saldature bis", "description": "x"}

        out = run(factory.proposals([{"discipline": "saldatura"}], think,
                                    lambda spec: {"action": "potenzia", "target": "saldature", "creatable": False, "reason": "strong_match"}, self.CATEGORIES))
        self.assertEqual(out[0]["improve"], "saldature")
        self.assertFalse(out[0]["creatable"])


class MinutesTest(unittest.TestCase):
    def test_round_trip_listing_and_hostile_ids(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch("config.STATE_DIR", Path(tmp)):
            path = minutes.save("mt-abc", {"complete": True})
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)
            self.assertEqual(minutes.load("mt-abc"), {"complete": True})
            self.assertEqual(minutes.recent(), ["mt-abc"])
            for bad in ("../x", "A", "", "a/b"):
                with self.assertRaises(ValueError):
                    minutes.save(bad, {})
                with self.assertRaises(ValueError):
                    minutes.load(bad)
            with self.assertRaises(LookupError):
                minutes.load("mt-none")


@unittest.skipUnless(getattr(nuxiva_native, "meeting_apply", None), "motore nativo non installato")
class NativeIntegrationTest(unittest.TestCase):
    def test_real_engine_enforces_the_answer_obligation(self):
        async def speak(turn, meeting):
            who = turn["speaker"]
            if who == "ceo":
                return {"op": "close", "text": "deciso"}
            if turn["reason"] == "owes_answer":
                return {"op": "post", "kind": "answer", "text": "risposta", "reply_to": turn["reply_to"]}
            if who == "b":
                return {"op": "post", "kind": "objection", "text": "non convince", "reply_to": 1}
            return {"op": "post", "kind": "position", "text": "parere"}

        out = run(session.run("m9", "t", "ceo", {"a": "", "b": ""}, speak))
        self.assertTrue(out["complete"])
        self.assertEqual(out["meeting"]["overridden"], [])


if __name__ == "__main__":
    unittest.main()
