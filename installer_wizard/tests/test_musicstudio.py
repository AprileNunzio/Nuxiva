import asyncio
import unittest
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from agenti.brain.llm import BrainUnavailable
from agenti.musicstudio import api, catalog, commands, composer, exporter, generator, genres, schema, service, store, theory
from agenti.shares import archive
from agenti.tasks.registry import registry
from tests.musicstudio_sandbox import Sandbox


class SchemaTest(unittest.TestCase):
    def test_clamps_and_defaults(self):
        project = schema.clean_project({"tempo": 9999, "beats": 99, "genre": "x", "tracks": [{"role": "nope", "volume": 99, "pan": -9, "clips": [{"start": -5, "notes": [{"p": 500, "v": 9, "t": "a"}]}]}]})
        self.assertEqual((project["tempo"], project["beats"], project["genre"]), (220, 7, "pop"))
        track = project["tracks"][0]
        self.assertEqual((track["volume"], track["pan"], track["role"]), (1.5, -1, "lead"))
        self.assertEqual(track["clips"][0]["notes"][0]["p"], 127)

    def test_effects_and_vocal_validation(self):
        track = schema.clean_track({"role": "vocal", "effects": [{"type": "reverb", "params": {"mix": 5}}, {"type": "evil"}],
                                    "clips": [{"vocal": {"text": "<script>ciao</script>", "lang": "zz1", "asset": "../x.wav"}}]})
        self.assertEqual(len(track["effects"]), 1)
        self.assertEqual(track["effects"][0]["params"]["mix"], 1)
        vocal = track["clips"][0]["vocal"]
        self.assertNotIn("<", vocal["text"])
        self.assertEqual((vocal["lang"], vocal["asset"]), ("it", ""))


class GeneratorTest(unittest.TestCase):
    def test_every_genre_arranges(self):
        for genre in catalog.GENRES:
            with self.subTest(genre=genre):
                project = generator.arrange({"genre": genre, "bars": 32, "seed": 5})
                self.assertEqual(project["genre"], genre)
                self.assertGreaterEqual(len(project["tracks"]), 3)
                self.assertEqual(sum(s["bars"] for s in project["structure"]), 32)
                for track in project["tracks"]:
                    self.assertTrue(track["clips"])
                    for clip in track["clips"]:
                        self.assertTrue(all(0 <= n["p"] <= 127 and n["t"] < clip["length"] + 0.01 for n in clip["notes"]))

    def test_theory_triads(self):
        self.assertEqual(theory.triad(0, "major", 0), (0, "maj"))
        self.assertEqual(theory.triad(0, "major", 5), (9, "min"))
        self.assertEqual(theory.triad(0, "minor", 0), (0, "min"))

    def test_add_layer_and_vocal(self):
        project = generator.arrange({"genre": "pop", "seed": 1, "roles": ["drums"]})
        track = generator.add_layer(project, "bass", "bass_sub", seed=2)
        self.assertEqual(track["instrument"], "bass_sub")
        with self.assertRaises(schema.SpecError):
            generator.add_layer(project, "vocal")
        vocal = generator.vocal_track(project, "ciao uno\n\nciao due", "it")
        self.assertEqual(len(vocal["clips"]), 2)


class GenreDataTest(unittest.TestCase):
    def test_registry_is_consistent(self):
        self.assertGreaterEqual(len(genres.ALL), 100)
        self.assertEqual(len(genres.IDS), len(set(genres.IDS)))
        for item in genres.ALL:
            with self.subTest(genre=item.id):
                size = item.beats * 4
                for lane, pattern in item.drums.items():
                    self.assertIn(lane, catalog.LANES)
                    self.assertEqual(size % len(pattern), 0)
                self.assertEqual(size % len(item.bass), 0)
                self.assertEqual(size % len(item.comp), 0)
                for ref in (item.kit, item.bass_i, item.chords_i, item.lead_i, item.pad_i, item.arp_i):
                    self.assertIn(ref, catalog.BY_ID)
                self.assertIn(item.mode, catalog.MODES)
                self.assertTrue(not item.prog or item.prog in theory.NAMED)
                self.assertTrue(item.tags and item.feel)

    def test_search_and_families(self):
        self.assertEqual(genres.search("una tarantella veloce")[0].id, "tarantella")
        self.assertEqual(genres.search("canzone napoletana")[0].id, "napoletana")
        self.assertIn("blues", genres.families()["blues"])


class ComposerTest(unittest.TestCase):
    def test_heuristic(self):
        spec = composer.heuristic("una base trap triste a 140 bpm")
        self.assertEqual((spec["genre"], spec["tempo"], spec["mode"]), ("trap", 140, "minor"))
        self.assertFalse(composer.heuristic("una canzone strumentale pop")["vocals"])

    def test_plan_uses_brain_and_validates(self):
        data = {"title": "Notte", "genre": "lofi", "tempo": 400, "root": 9, "mode": "minor", "bars": 24, "roles": ["drums", "bass", "vocal", "x"],
                "instruments": {"bass": "bass_sub", "lead": "kit_808"}, "vocals": True, "lang": "en", "lyrics": "line one\nline two"}
        with mock.patch.object(composer, "generate", mock.AsyncMock(return_value=data)):
            spec = asyncio.run(composer.plan("canzone lofi"))
        self.assertEqual((spec["genre"], spec["tempo"], spec["root"], spec["roles"], spec["instruments"]), ("lofi", 200, 9, ["drums", "bass"], {"bass": "bass_sub"}))


class StoreTest(Sandbox):
    def test_roundtrip_and_split(self):
        project = generator.arrange({"genre": "house", "seed": 3})
        store.save(project)
        files = sorted(p.name for p in (self.root / "store" / project["id"] / "tracks").iterdir())
        self.assertEqual(len(files), len(project["tracks"]))
        self.assertEqual(store.load(project["id"])["tracks"][0]["id"], project["tracks"][0]["id"])
        project["tracks"].pop()
        store.save(project)
        self.assertEqual(len(list((self.root / "store" / project["id"] / "tracks").iterdir())), len(project["tracks"]))
        store.remove(project["id"])
        self.assertEqual(store.ids(), [])
        with self.assertRaises(KeyError):
            store.load("../etc")


class ServiceTest(Sandbox):
    def test_create_falls_back_without_brain(self):
        async def run():
            project = service.create("una base house")
            await asyncio.sleep(0)
            return project

        with mock.patch.object(composer, "generate", mock.AsyncMock(side_effect=BrainUnavailable("off"))), mock.patch.object(service, "background", lambda coro: asyncio.get_event_loop().create_task(coro)):
            async def main():
                project = await run()
                for _ in range(1200):
                    await asyncio.sleep(0.05)
                    if service.status(project["id"])["state"] in ("done", "error"):
                        break
                return project

            project = asyncio.run(main())
        self.assertEqual(service.status(project["id"])["state"], "done")
        self.assertEqual(store.load(project["id"])["genre"], "house")
        task = registry.get(service.status(project["id"])["task"])
        self.assertEqual(task["state"], "done")
        self.assertEqual(task["offer"]["actions"][0]["id"], "listen")
        self.assertTrue(list((self.root / "share").rglob("*.wav")))

    def test_effect_and_tempo(self):
        project = generator.arrange({"genre": "pop", "seed": 1})
        store.save(project)
        updated = service.add_effect(project["id"], "reverb", "bass")
        bass = next(t for t in updated["tracks"] if t["role"] == "bass")
        self.assertIn("reverb", [e["type"] for e in bass["effects"]])
        self.assertEqual(service.set_tempo(project["id"], 500)["tempo"], 220)
        with self.assertRaises(schema.SpecError):
            service.add_effect(project["id"], "evil")


class ApiTest(Sandbox):
    def setUp(self):
        super().setUp()
        app = FastAPI()
        app.dependency_overrides[api.require_admin] = lambda: "admin"
        app.include_router(api.admin_routes)
        self.client = TestClient(app)
        self.project = generator.arrange({"genre": "pop", "seed": 9})
        store.save(self.project)
        self.pid = self.project["id"]

    def test_catalog_and_listing(self):
        body = self.client.get("/api/musicstudio/catalog").json()
        self.assertEqual(len(body["instruments"]), len(catalog.INSTRUMENTS))
        self.assertEqual(len(self.client.get("/api/musicstudio/projects").json()["projects"]), 1)

    def test_layers_put_delete(self):
        added = self.client.post(f"/api/musicstudio/projects/{self.pid}/layers", json={"role": "fx"})
        self.assertEqual(added.status_code, 200)
        self.assertEqual(self.client.post(f"/api/musicstudio/projects/{self.pid}/layers", json={"role": "vocal"}).status_code, 400)
        body = self.client.get(f"/api/musicstudio/projects/{self.pid}").json()
        body["tempo"] = 77
        self.assertEqual(self.client.put(f"/api/musicstudio/projects/{self.pid}", json=body).json()["tempo"], 77)
        self.assertEqual(self.client.delete(f"/api/musicstudio/projects/{self.pid}").status_code, 200)
        self.assertEqual(self.client.get(f"/api/musicstudio/projects/{self.pid}").status_code, 404)

    def test_traversal_and_extra_fields(self):
        self.assertEqual(self.client.get("/api/musicstudio/projects/..%2Fx").status_code, 404)
        self.assertEqual(self.client.get(f"/api/musicstudio/projects/{self.pid}/assets/..%2Fmeta.json").status_code, 404)
        self.assertEqual(self.client.post("/api/musicstudio/projects", json={"prompt": "abc", "evil": 1}).status_code, 422)

    def test_export_requires_wav(self):
        self.assertEqual(self.client.post(f"/api/musicstudio/projects/{self.pid}/export", content=b"nope").status_code, 400)
        ok = self.client.post(f"/api/musicstudio/projects/{self.pid}/export", content=b"RIFF" + b"\x00" * 40)
        self.assertEqual(ok.status_code, 200)
        folder = self.root / "share" / archive.FOLDERS["produzioni"] / ok.json()["folder"]
        self.assertTrue((folder / "progetto.json").is_file())

    def test_translate_without_brain(self):
        with mock.patch.object(service.lyr, "generate", mock.AsyncMock(side_effect=BrainUnavailable("off"))):
            project = store.load(self.pid)
            project["lyrics"] = schema.clean_lyrics({"lang": "it", "text": "ciao"})
            store.save(project)
            self.assertEqual(self.client.post(f"/api/musicstudio/projects/{self.pid}/translate", json={"lang": "en"}).status_code, 503)


class VoiceTest(Sandbox):
    def say(self, text):
        return asyncio.run(commands.answer(text))

    def test_patterns(self):
        self.assertTrue(commands.CREATE.search("crea una canzone lo-fi rilassante"))
        self.assertTrue(commands.CREATE.search("componi un brano rock"))
        self.assertFalse(commands.CREATE.search("metti una canzone di vasco"))

    def test_layer_effect_tempo_and_unknown(self):
        project = generator.arrange({"genre": "pop", "seed": 1, "roles": ["drums"]})
        store.save(project)
        reply, _ = self.say("aggiungi un basso")
        self.assertIn("basso", reply)
        self.assertIn("bass", [t["role"] for t in store.load(project["id"])["tracks"]])
        self.say("aggiungi un riverbero al basso")
        bass = next(t for t in store.load(project["id"])["tracks"] if t["role"] == "bass")
        self.assertIn("reverb", [e["type"] for e in bass["effects"]])
        self.say("rendi la canzone più veloce")
        self.assertGreater(store.load(project["id"])["tempo"], project["tempo"])
        with self.assertRaises(LookupError):
            self.say("che tempo fa domani")

    def test_without_project_is_ignored(self):
        with self.assertRaises(LookupError):
            self.say("aggiungi un basso")


class ExporterTest(Sandbox):
    def test_unsafe_title_is_sanitised(self):
        project = generator.arrange({"genre": "pop", "seed": 1, "title": "../../evil"})
        store.save(project)
        name = exporter.save(project, b"RIFF0000")["folder"]
        self.assertNotIn("..", name)
        self.assertTrue((self.root / "share" / archive.FOLDERS["produzioni"] / name).is_dir())
