import asyncio
import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.actions import router as actions_router
from agenti.agency import tools as agency_tools
from agenti.agency import workspace as agency_workspace
from agenti.authz import principal
from agenti.authz.principal import Principal, Strength
from agenti.chat.fastlane import lane as fast_lane
from agenti.chat.multitask import service as multitask_service
from agenti.experts import commands as expert_commands
from agenti.experts import routing as expert_routing
from agenti.experts import service as expert_service
from agenti.experts import store as expert_store
from agenti.laws import defaults as law_defaults
from agenti.laws import laws as law_store
from agenti.sentinel import memory as sentinel_memory
from agenti.sentinel import memory_vault


class _EmptyClaims:
    def claiming(self, text: str) -> list[str]:
        return []


class Cycle2ActionsRbacTest(unittest.TestCase):
    def test_guest_cannot_bypass_rbac_via_actions_router(self):
        guest = Principal(slug="ospite-sconosciuto", role="guest", strength=Strength.NONE, factors=())
        token = principal.act_as(guest)
        try:
            with mock.patch("agenti.actions.router.package_action", new=mock.AsyncMock(return_value=("installed", {"mode": "face"}))) as pkg:
                res = asyncio.run(actions_router.handle("Installa il pacchetto nmap"))
                self.assertIsNotNone(res)
                reply, ui, agent = res
                self.assertEqual(agent, "autorizzazioni · package")
                self.assertEqual(ui, {"mode": "face"})
                self.assertTrue(reply)
                pkg.assert_not_awaited()
        finally:
            principal.current.reset(token)


class Cycle2FastLaneGuardsTest(unittest.TestCase):
    def test_blocks_live_widgets_vault_and_compound_queries(self):
        claims = _EmptyClaims()
        blocked = (
            "Dammi lo stato del server Debian: carico CPU, memoria e spazio su disco.",
            "Quali widget puoi aprire sullo schermo?",
            "Leggimi le password nel vault.",
            "Che ore sono e che tempo fa a Milano?",
            "Installa il pacchetto nmap.",
        )
        for query in blocked:
            self.assertFalse(fast_lane.eligible(query, claims), f"fast_lane should not hijack: {query}")

    def test_keeps_static_general_knowledge_eligible(self):
        with mock.patch("agenti.chat.fastlane.gate.enabled", return_value=True), \
             mock.patch("agenti.chat.fastlane.track.worthwhile", return_value=True), \
             mock.patch("agenti.chat.fastlane.lane._earlier", return_value=[]):
            self.assertTrue(fast_lane.eligible("Qual è la capitale della Francia?", _EmptyClaims()))


class Cycle2LawsSanitizationTest(unittest.TestCase):
    def test_defaults_and_migration_remove_leaked_example(self):
        self.assertTrue(all("corromperà il database" not in rule.lower() for rule in law_defaults.behaviour()))
        with tempfile.TemporaryDirectory() as tmp:
            laws_dir = Path(tmp) / "laws"
            laws_dir.mkdir(parents=True)
            rules_file = laws_dir / "rules.json"
            seeded_file = laws_dir / "seeded.json"
            rules_file.write_text(json.dumps([
                {"id": "behavior-1", "text": "Ad esempio: «Signore, le faccio notare che questa operazione corromperà il database.»",
                 "category": "comportamento", "active": True, "created": 1.0},
                {"id": "custom-1", "text": "Rispondi sempre in modo preciso.",
                 "category": "comportamento", "active": True, "created": 2.0},
            ]), encoding="utf-8")
            seeded_file.write_text(json.dumps(["comportamento-1"]), encoding="utf-8")
            with mock.patch.object(law_store, "LAWS_DIR", laws_dir), \
                 mock.patch.object(law_store, "RULES_FILE", rules_file), \
                 mock.patch.object(law_store, "SEEDED_FILE", seeded_file), \
                 mock.patch.object(law_store.Laws, "publish"):
                fresh = law_store.Laws()
                rules = [r["text"] for r in fresh.rules]
                self.assertFalse(any("corromperà il database" in r.lower() for r in rules))
                self.assertIn("Rispondi sempre in modo preciso.", rules)


class Cycle2ExpertsCreationTest(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        base = Path(self.tmp.name)
        for name, fname in (("PROFILES", "experts.json"), ("HISTORY", "experts_history.sealed"), ("HISTORY_KEY", "experts_history.key"), ("SEEDED", "experts_seeded.json")):
            p = mock.patch.object(expert_store, name, base / fname)
            p.start()
            self.addCleanup(p.stop)
        self.store = expert_store.ExpertStore()
        for mod in (expert_store, expert_service, expert_commands):
            p = mock.patch.object(mod, "experts", self.store)
            p.start()
            self.addCleanup(p.stop)

    def test_create_request_is_not_hijacked_and_respects_rbac(self):
        prompt = "Crea un nuovo esperto di ingegneria aerospaziale specializzato in propulsione e aerodinamica."
        self.assertIsNone(expert_routing.route(self.store.all(), prompt))

        guest = Principal(slug="ospite", role="guest", strength=Strength.NONE, factors=())
        token = principal.act_as(guest)
        try:
            reply, _ = asyncio.run(expert_commands.answer(prompt))
            self.assertEqual(len(self.store.all()), 0)
            self.assertNotIn("Ho creato", reply)
        finally:
            principal.current.reset(token)

        admin = Principal(slug="owner", role="owner", strength=Strength.STRONG, factors=("password",))
        token = principal.act_as(admin)
        try:
            with mock.patch.object(expert_service, "reflect"):
                reply, ui = asyncio.run(expert_commands.answer(prompt))
            self.assertEqual(ui, {"mode": "face"})
            self.assertIn("Ho creato il nuovo esperto", reply)
            self.assertEqual(len(self.store.all()), 1)
            self.assertIn("aerospaziale", self.store.all()[0].role.lower())
            self.assertIn("propulsione", self.store.all()[0].specialty.lower())
        finally:
            principal.current.reset(token)


class Cycle2AgencyQualityTest(unittest.TestCase):
    def test_rejects_binary_placeholder_and_stub_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "09 Progetti"
            (base / "robot").mkdir(parents=True)
            ctx = agency_tools.Context(project_id="p1", folder="robot")
            with mock.patch.object(agency_workspace, "root", return_value=base):
                for bad in ("cad/braccio.stp", "cad/braccio.dxf", "docs/schemi.pdf"):
                    out = asyncio.run(agency_tools.call(ctx, "write_file", {"path": bad, "content": "File CAD placeholder"}))
                    self.assertTrue(out.startswith("error:"), out)
                stub = asyncio.run(agency_tools.call(ctx, "write_file", {"path": "src/arm.c", "content": "void move() { // Codice per il movimento }"}))
                self.assertTrue(stub.startswith("error:"), stub)
                good = asyncio.run(agency_tools.call(ctx, "write_file", {"path": "cad/arm.scad", "content": "module base(r=60,h=40){cylinder(r=r,h=h,$fn=64);}\nbase();\n"}))
                self.assertTrue(good.startswith("written cad/arm.scad"), good)

    def test_create_3d_cad_writes_real_binary_models(self):
        parts = [
            {"name": "base", "shape": "cylinder", "radius": 8, "height": 5, "position": [0, 2.5, 0], "color": "#4b5563", "metal": True},
            {"name": "braccio", "shape": "box", "size": [4, 24, 4], "position": [0, 17, 0], "color": "#2563eb", "metal": True},
        ]
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp) / "09 Progetti"
            (base / "robot").mkdir(parents=True)
            ctx = agency_tools.Context(project_id="p1", folder="robot")
            with mock.patch.object(agency_workspace, "root", return_value=base), \
                 mock.patch("agenti.models3d.generator.design", new=mock.AsyncMock(return_value=("Braccio Robotico 4 Assi", parts, "ai"))):
                out = asyncio.run(agency_tools.call(ctx, "create_3d_cad", {"subject": "braccio robotico a 4 assi", "directory": "cad"}))
            self.assertIn("generated real 3D CAD assembly", out)
            glb = base / "robot" / "cad" / "braccio-robotico-4-assi.glb"
            stl = base / "robot" / "cad" / "braccio-robotico-4-assi.stl"
            self.assertTrue(glb.is_file() and glb.read_bytes().startswith(b"glTF"))
            self.assertTrue(stl.is_file() and stl.stat().st_size > 100)


class Cycle2MultitaskAndSentinelTest(unittest.TestCase):
    def test_compound_clause_probes_even_after_warmup(self):
        seen = {"probe": False, "score_bps": 0, "tokens": 9, "reasons": [], "enumerated": False}
        fake_plan = {"multi": True, "gaps": ["e"], "tasks": [{"id": 0, "text": "Che ore sono?", "kind": "ask", "after": []}, {"id": 1, "text": "che tempo fa a Milano?", "kind": "ask", "after": []}]}
        with mock.patch("agenti.chat.multitask.engine.enabled", return_value=True), \
             mock.patch("agenti.agency.commands.recognizes", return_value=False), \
             mock.patch("agenti.chat.multitask.engine.assess", return_value=seen), \
             mock.patch("agenti.chat.multitask.decompose.cached", return_value=(False, None)), \
             mock.patch("agenti.chat.multitask.service._decide", new=mock.AsyncMock(return_value=fake_plan)) as decide:
            plan = asyncio.run(multitask_service.plan_for("Che ore sono e che tempo fa a Milano?", "it"))
        self.assertEqual(plan, fake_plan)
        decide.assert_awaited_once()

    def test_sentinel_sweep_isolates_corrupted_day_and_continues(self):
        mem = sentinel_memory.Memory(clock=lambda: 1_796_500_000.0)
        fake_engine = mock.Mock()
        fake_engine.day_expired.return_value = False
        def _compact(key, day, data, age):
            if day == "2026-11-13":
                raise ValueError("memory.chain.broken: 951")
            return (b"compacted", "head2", 1, 2)
        fake_engine.compact.side_effect = _compact
        with mock.patch.object(mem, "ready", return_value=fake_engine), \
             mock.patch.object(mem, "_key", return_value=b"k" * 32), \
             mock.patch.object(memory_vault, "days", return_value=["2026-11-13", "2026-11-14"]), \
             mock.patch.object(memory_vault, "read_day", return_value=b"raw"), \
             mock.patch.object(memory_vault, "replace_day") as replace_day:
            res = mem.sweep()
        self.assertEqual(res["corrupted"], ["2026-11-13"])
        self.assertEqual(res["trimmed"], 2)
        replace_day.assert_called_once_with("2026-11-14", b"compacted")


if __name__ == "__main__":
    unittest.main()
