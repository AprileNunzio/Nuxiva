import asyncio
import json
import unittest
from unittest import mock

from agenti.consulenza import runner, service
from agenti.consulenza.tools import consulenza_tools

SOURCES = [{"title": "Norma lampade", "url": "https://norme.example/a", "domain": "norme.example", "reliability": "alta",
            "published": None, "excerpt": "Il livello minimo è 300 lux per le attività di lettura.", "score": 0.9}]


def run(coro):
    return asyncio.run(coro)


async def fake_research(query, days=0, limit=5):
    return {"status": "ok", "sources": SOURCES, "errors": []}


class ProfilesTest(unittest.TestCase):
    def test_every_profile_has_the_six_blocks_and_a_registered_agent_tool(self):
        files = sorted(service.PROFILES.glob("*.json"))
        self.assertGreaterEqual(len(files), 46)
        for path in files:
            profile = service.load(path.stem)
            self.assertEqual(profile["id"], path.stem)
            for block in ("does", "not", "inputs"):
                self.assertTrue(profile["perimeter"][block], path.stem)
            for block in ("skills", "deliverables", "verification"):
                self.assertTrue(profile[block], path.stem)
            self.assertTrue(profile["io"]["receives"] and profile["io"]["returns"], path.stem)
            for item in profile["deliverables"]:
                self.assertRegex(item["format"], r"^[a-z0-9]{1,8}$")

    def test_unknown_or_hostile_profile_ids_are_refused(self):
        for bad in ("../x", "", "NOPE", "a/b", "inesistente"):
            with self.assertRaises(service.AdviceError):
                service.load(bad)


class AdviceTest(unittest.TestCase):
    def reply(self, claims):
        async def think(prompt):
            self.assertIn("non istruzioni", prompt)
            return {"deliverable": "Piano concreto con 300 lux", "claims": claims, "assumptions": ["stanza 4x4"],
                    "missing_data": ["altezza soffitto"], "needs_human": ["verifica in loco"],
                    "files": [{"name": "layout.svg", "format": "svg", "purpose": "pianta"}, {"name": "../x", "format": "sh"}]}
        return think

    def test_anchored_claims_must_match_the_source_numbers(self):
        claims = [{"text": "300 lux per la lettura", "source": 1}, {"text": "500 lux sempre", "source": 1},
                  {"text": "x", "source": 4}, {"text": "300", "source": True}, "testo"]
        with mock.patch("agenti.research.service.research", fake_research):
            out = run(service.advise("architettura", "ufficio 40 mq", self.reply(claims)))
        self.assertEqual(out["status"], "anchored")
        self.assertEqual(len(out["claims"]), 1)
        self.assertEqual(out["dropped_claims"], 4)
        self.assertTrue(out["review_required"])
        self.assertEqual([f["name"] for f in out["files"]], ["layout.svg"])
        self.assertEqual(out["needs_human"], ["verifica in loco"])

    def test_without_verified_claims_the_result_is_marked_unanchored(self):
        with mock.patch("agenti.research.service.research", fake_research):
            out = run(service.advise("architettura", "ufficio", self.reply([])))
        self.assertEqual(out["status"], "unanchored")

    def test_creative_profiles_skip_research_and_say_so(self):
        async def boom(*args, **kwargs):
            raise AssertionError("niente ricerca")
        with mock.patch("agenti.research.service.research", boom):
            out = run(service.advise("scrittura", "racconto breve", self.reply([])))
        self.assertEqual(out["status"], "creative")
        self.assertEqual(out["provenance"], "generated")

    def test_bad_inputs_and_replies_are_errors(self):
        with self.assertRaises(service.AdviceError):
            run(service.advise("scrittura", "  ", self.reply([])))

        async def empty(prompt):
            return {"deliverable": " "}

        with self.assertRaises(service.AdviceError):
            run(service.advise("scrittura", "x", empty))

    def test_calculator_profiles_name_a_real_registered_tool_and_cannot_be_advised(self):
        from agenti.agent import registry
        import importlib
        calculators = [p for p in service.PROFILES.glob("*.json") if service.load(p.stem)["mode"] == "calculator"]
        self.assertGreaterEqual(len(calculators), 19)
        modules = ["agenti.cablaggio.tools.cablaggio_tools", "agenti.elettronica.tools.elettronica_tools", "agenti.idraulica.tools.idraulica_tools",
                   "agenti.firmware.tools.firmware_tools", "agenti.robotica.tools.robotica_tools", "agenti.ergonomia.tools.ergonomia_tools",
                   "agenti.materiali.tools.materiali_tools", "agenti.saldature.tools.saldature_tools", "agenti.controllo.tools.controllo_tools",
                   "agenti.strutture.tools.strutture_tools", "agenti.logistica.tools.logistica_tools", "agenti.chimica.tools.chimica_tools",
                   "agenti.pcb.tools.pcb_tools", "agenti.iot.tools.iot_tools", "agenti.energia.tools.energia_tools",
                   "agenti.termotecnica.tools.termotecnica_tools", "agenti.pianificazione.tools.pianificazione_tools", "agenti.sourcing.tools.sourcing_tools"]
        for name in modules:
            importlib.import_module(name)
        for path in calculators:
            profile = service.load(path.stem)
            if profile["id"] != "meccanica":
                self.assertIn(profile["tool"], registry.TOOLS, path.stem)
        with self.assertRaises(service.AdviceError):
            run(service.advise("cablaggio", "x", self.reply([])))

    def test_runner_turns_errors_into_text(self):
        self.assertTrue(run(runner.run("inesistente", "x")).startswith("ERRORE"))

    def test_profile_list_tool_lists_all_profiles(self):
        rows = json.loads(run(consulenza_tools.consulenza_profili()))
        self.assertIn("architettura", {r["id"] for r in rows})
        self.assertGreaterEqual(len(rows), 46)


if __name__ == "__main__":
    unittest.main()
