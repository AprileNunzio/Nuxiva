from __future__ import annotations

import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT) not in sys.path:
    sys.path.insert(0, str(ROOT))

from agenti.chat import social_intro
from agenti.people import onboarding_engine, onboarding_extract, people


class SocialOnboardingTest(unittest.TestCase):
    def setUp(self) -> None:
        self._tmp = tempfile.TemporaryDirectory()
        self.tmp_dir = Path(self._tmp.name)
        self._orig_dir = people.PEOPLE_DIR
        people.PEOPLE_DIR = self.tmp_dir / "people"
        people.PEOPLE_DIR.mkdir(parents=True, exist_ok=True)
        self.engine = onboarding_engine.OnboardingOrchestrator()

        owner = people.ensure("marco", "Marco Aprile")
        owner["first_name"] = "Marco"
        owner["role"] = "owner"
        owner["authorization"] = "critical"
        people.save(owner)

        guest = people.ensure("ospite-uno", "Ospite Uno")
        guest["role"] = "guest"
        guest["authorization"] = "info"
        people.save(guest)

    def tearDown(self) -> None:
        self.engine.abort()
        people.PEOPLE_DIR = self._orig_dir
        self._tmp.cleanup()

    def test_sister_introduction_consent_permissions_and_reciprocal_link(self) -> None:
        parsed = onboarding_extract.parse_introduction("Nuxiva, ti presento mia sorella Angelika")
        self.assertEqual(parsed, {"name": "Angelika", "relation": "sorella"})

        started = self.engine.start("marco", parsed["name"], parsed["relation"], [101], now=100.0)
        self.assertEqual(started["phase"], "pending_consent")
        self.assertIsNone(people.load("angelika"))

        active = self.engine.set_consent(True, now=104.0)
        self.assertEqual(active["phase"], "active")

        angelika = people.load("angelika")
        self.assertIsNotNone(angelika)
        self.assertEqual(angelika["role"], "family")
        self.assertEqual(angelika["authorization"], "home")
        self.assertTrue(any(r["person"] == "marco" and r["type"] == "fratello" for r in angelika["relations"]))

        marco = people.load("marco")
        self.assertTrue(any(r["person"] == "angelika" and r["type"] == "fratello" for r in marco["relations"]))

    def test_zero_trust_cap_prevents_guest_privilege_escalation(self) -> None:
        self.engine.start("ospite-uno", "Giulia", "sorella", [201], now=100.0)
        self.engine.set_consent(True, now=102.0)
        giulia = people.load("giulia")
        self.assertIsNotNone(giulia)
        self.assertEqual(giulia["role"], "family")
        self.assertEqual(giulia["authorization"], "info")

    def test_collision_and_dynamic_spelling_then_chat_and_undo(self) -> None:
        existing = people.ensure("angelica", "Angelica Rossi")
        existing["first_name"] = "Angelica"
        people.save(existing)

        self.engine.start("marco", "Angelika", "amica", [12], now=100.0)
        active = self.engine.set_consent(True, now=101.0)
        self.assertEqual(active["reasoning"]["action"], "ask_last_name")

        r1 = self.engine.process_reply("Il mio cognome è Bianchi", now=105.0)
        self.assertEqual(r1["decision"]["action"], "ask_spelling")
        self.assertEqual(len(r1["decision"]["candidates"]), 2)

        r2 = self.engine.process_reply("Si scrive con la k, Angelika", now=109.0)
        self.assertEqual(r2["decision"]["action"], "ask_topic")
        self.assertEqual(r2["decision"]["topic"], "mood")

        r3 = self.engine.process_reply("Sono felice, ho 28 anni e mi piace mangiare la pizza", now=114.0)
        self.assertTrue(any(f["field"] == "food_likes" for f in r3["facts_added"]))
        self.assertTrue(any(f["field"] == "birthday" for f in r3["facts_added"]))
        food_id = next(f["id"] for f in r3["facts_added"] if f["field"] == "food_likes")

        self.assertTrue(self.engine.undo_fact(food_id))
        saved = people.load(active["target_slug"])
        self.assertEqual(saved.get("food_likes") or [], [])

    def test_presenter_exclusion_gate_and_vision_traits_sync(self) -> None:
        self.engine.start("marco", "Elena", "amica", [77], now=100.0)
        self.engine.set_consent(True, now=101.0)

        presenter_emb = [1.0, 0.0, 0.0, 0.0]
        rejected = self.engine.ingest_voice([0.96, 0.25, 0.0, 0.0], presenter_emb, 22.0, 0.0, 2.0)
        self.assertFalse(rejected["accepted"])
        self.assertEqual(rejected["verdict"]["reason"], "presenter_voice_detected")

        accepted = self.engine.ingest_voice([0.0, 1.0, 0.0, 0.0], presenter_emb, 22.0, 0.0, 2.5)
        self.assertTrue(accepted["accepted"])
        self.assertEqual(accepted["snapshot"]["voice_pct"], 25)

        vis = self.engine.ingest_vision(77, 88, {"glasses": True, "hair": "brown", "attire": "blue"})
        self.assertEqual(vis["face_pct"], 88)
        elena = people.load("elena")
        keys = {c["key"] for c in elena.get("custom") or []}
        self.assertIn("vision:glasses", keys)
        self.assertIn("vision:hair", keys)

    def test_multi_unknown_disambiguation_opt_out_and_abort(self) -> None:
        s = self.engine.start("marco", "Sofia", "", [1, 2], now=100.0)
        self.assertEqual(s["phase"], "disambiguate_target")
        self.engine.set_consent(True, now=102.0)
        res = self.engine.process_reply("Non ho voglia di chiacchierare adesso", now=106.0)
        self.assertEqual(res["decision"]["action"], "silent_observe")
        aborted = self.engine.abort(now=110.0)
        self.assertTrue(aborted["aborted"])
        self.assertIsNone(people.load("sofia"))

    def test_social_intro_chat_bridge_music_offer(self) -> None:
        onboarding_engine.orchestrator.abort()
        res = social_intro.handle("Ti presento mia sorella Chiara")
        self.assertIsNotNone(res)
        self.assertIn("Chiara", res[0])
        yes = social_intro.handle("Sì certo va bene")
        self.assertIsNotNone(yes)
        onboarding_engine.orchestrator.abort()


if __name__ == "__main__":
    unittest.main()
