import asyncio
import unittest
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from agenti.musicstudio import api, composer, generator, edits, imports, library, songtext, schema, service, store, voicebank
from agenti.shares import archive
from tests.musicstudio_sandbox import Sandbox


class BridgeTest(Sandbox):
    def setUp(self):
        super().setUp()
        patch = mock.patch("agenti.music.layout.archive.ROOT", self.root / "share")
        patch.start()
        self.addCleanup(patch.stop)
        self.project = generator.arrange({"genre": "pop", "seed": 2, "title": "Alba"})
        store.save(self.project)

    def test_library_publish_tags_and_lyrics(self):
        self.project["lyrics"] = schema.clean_lyrics({"lang": "it", "text": "ciao mondo"})
        with mock.patch.object(library, "_rescan") as rescan:
            relative = library.publish(self.project, b"RIFF" + b"\x00" * 40)
        rescan.assert_called_once()
        path = self.root / "share" / archive.FOLDERS["musica"] / relative
        self.assertTrue(path.is_file())
        self.assertIn("Nuxiva Studio", relative)
        self.assertTrue(path.with_suffix(".lrc").is_file())

    def test_browse_and_resolve_block_traversal(self):
        folder = archive.folder("scambio")
        (folder / "a.wav").write_bytes(b"RIFF")
        (folder / "note.txt").write_text("x")
        self.assertEqual([r["path"] for r in imports.browse("scambio")], ["a.wav"])
        with self.assertRaises(schema.SpecError):
            imports.browse("documenti")
        with self.assertRaises(schema.SpecError):
            imports.resolve("scambio", "../../etc/passwd")
        self.assertEqual(imports.resolve("scambio", "a.wav").name, "a.wav")

    def test_bring_adds_audio_track(self):
        folder = archive.folder("scambio")
        (folder / "loop.wav").write_bytes(b"RIFF")

        def fake(source, target):
            target.write_bytes(b"RIFF")
            return 4.0

        with mock.patch.object(imports, "convert", fake):
            updated = asyncio.run(imports.bring(self.project["id"], "scambio", "loop.wav"))
        track = updated["tracks"][-1]
        self.assertEqual(track["role"], "vocal")
        self.assertTrue(track["clips"][0]["vocal"]["asset"])
        self.assertGreater(track["clips"][0]["length"], 3)

    def test_revoice_resynthesizes(self):
        project = store.load(self.project["id"])
        project["lyrics"] = schema.clean_lyrics({"lang": "it", "text": "uno due tre"})
        project["tracks"].append(generator.vocal_track(project, "uno due tre", "it"))
        store.save(project)
        tid = project["tracks"][-1]["id"]
        voices = mock.AsyncMock(return_value=b"RIFF" + b"\x00" * 40)
        with mock.patch("agenti.voices.synthesis.synthesize", voices):
            updated = asyncio.run(service.revoice(project["id"], tid, "im_nicola", 1.2))
        clip = next(t for t in updated["tracks"] if t["id"] == tid)["clips"][0]["vocal"]
        self.assertEqual((clip["voice"], clip["speed"]), ("im_nicola", 1.2))
        self.assertTrue(clip["asset"])
        with self.assertRaises(KeyError):
            asyncio.run(service.revoice(project["id"], "ffffffff", "x"))

    def test_voicebank_filters_language(self):
        data = {"voices": [{"id": "a", "name": "A", "lang": "it", "gender": "f", "engine": "kokoro", "installed": True},
                           {"id": "b", "name": "B", "lang": "en", "gender": "m", "engine": "kokoro", "installed": True},
                           {"id": "c", "name": "C", "lang": "it", "gender": "m", "engine": "piper", "installed": False},
                           {"id": "d", "name": "D", "lang": "it", "gender": "m", "engine": "studio", "installed": True, "multi": True}]}
        with mock.patch.object(voicebank.overview, "overview", mock.AsyncMock(return_value=data)):
            ids = [v["id"] for v in asyncio.run(voicebank.voices("it"))]
        self.assertEqual(sorted(ids), ["a", "d"])

    def test_api_bridge_endpoints(self):
        app = FastAPI()
        app.dependency_overrides[api.require_admin] = lambda: "admin"
        app.include_router(api.admin_routes)
        client = TestClient(app)
        pid = self.project["id"]
        self.assertEqual(client.get("/api/musicstudio/sources/segreto").status_code, 400)
        self.assertEqual(client.post(f"/api/musicstudio/projects/{pid}/imports", json={"source": "scambio", "path": "../x.wav"}).status_code, 400)
        self.assertEqual(client.post(f"/api/musicstudio/projects/{pid}/tracks/ffffffff/voice", json={"voice": "x"}).status_code, 404)
        with mock.patch.object(library, "_rescan"):
            ok = client.post(f"/api/musicstudio/projects/{pid}/export", content=b"RIFF" + b"\x00" * 40).json()
        self.assertTrue(ok["library"])


class BluesTest(unittest.TestCase):
    def test_twelve_bar_shuffle(self):
        project = generator.arrange({"genre": "blues", "seed": 4, "root": 9, "bars": 24})
        self.assertEqual(project["key"]["mode"], "blues")
        self.assertGreater(project["swing"], 0.3)
        self.assertEqual([c["quality"] for c in project["harmony"][:12]], ["dom7"] * 12)
        self.assertEqual([c["root"] for c in project["harmony"][:12]], [9, 9, 9, 9, 2, 2, 9, 9, 4, 2, 9, 4])
        self.assertEqual(next(t for t in project["tracks"] if t["role"] == "lead")["instrument"], "lead_guitar")

    def test_english_version_request(self):
        spec = composer.heuristic("Creami una canzone con sound blues di Napule è in versione inglese")
        self.assertEqual((spec["genre"], spec["lang"], spec["reference"]), ("blues", "en", True))


class EditsTest(unittest.TestCase):
    def setUp(self):
        self.project = generator.arrange({"genre": "blues", "seed": 1})

    def test_apply_valid_and_skip_invalid(self):
        done = edits.apply(self.project, [{"op": "set_track", "track": "bass", "volume": 9, "mute": True}, {"op": "add_effect", "track": "lead", "type": "reverb", "params": {"mix": 0.5}},
                                          {"op": "add_effect", "track": "lead", "type": "evil"}, {"op": "nope"}, "x", {"op": "set_tempo", "tempo": 1000}])
        self.assertEqual([d["op"] for d in done], ["set_track", "add_effect", "set_tempo"])
        bass = edits.find(self.project, "bass")
        self.assertEqual((bass["volume"], bass["mute"]), (1.5, True))
        self.assertEqual(self.project["tempo"], 220)

    def test_master_effect_and_instrument_role_guard(self):
        edits.apply(self.project, [{"op": "add_effect", "track": "master", "type": "compressor"}, {"op": "set_track", "track": "lead", "instrument": "kit_808"}])
        self.assertEqual([e["type"] for e in self.project["master"]["effects"]], ["compressor"])
        self.assertNotEqual(edits.find(self.project, "lead")["instrument"], "kit_808")

    def test_regenerate_and_remove(self):
        count = len(self.project["tracks"])
        edits.apply(self.project, [{"op": "regenerate", "track": "lead", "instrument": "lead_harmonica"}, {"op": "remove_track", "track": "pad"}])
        self.assertEqual(edits.find(self.project, "lead")["instrument"], "lead_harmonica")
        self.assertEqual(len(self.project["tracks"]), count - 1)


class SongTextTest(Sandbox):
    def test_reference_extraction(self):
        self.assertEqual(songtext.reference("crea una canzone blues di Napule è in versione inglese"), "Napule è")
        self.assertEqual(songtext.reference("una base rock di Vasco con la batteria"), "Vasco")
        self.assertEqual(songtext.reference("una canzone triste"), "")

    def test_match_requires_all_words(self):
        rows = {"tracks": [{"id": 1, "title": "Altro", "artist": "X", "album": ""}, {"id": 2, "title": "Napule è", "artist": "Y", "album": "Z"}]}
        with mock.patch.object(songtext.library, "search", return_value=rows):
            self.assertEqual(songtext.match("Napule è")["id"], 2)
            self.assertIsNone(songtext.match("Roma capoccia"))

    def test_web_search_requires_all_words(self):
        rows = [{"title": "Altro", "artist": "X", "plain": "no", "synced": []}, {"title": "Napule è", "artist": "Y", "plain": "uno\ndue", "synced": []}]
        with mock.patch.object(songtext.online, "search", mock.AsyncMock(return_value=rows)):
            found = asyncio.run(songtext.from_web("Napule è"))
            self.assertEqual((found["artist"], found["source"]), ("Y", "web"))
            self.assertIsNone(asyncio.run(songtext.from_web("Roma capoccia")))

    def test_find_prefers_library_then_web(self):
        web = {"id": 0, "title": "T", "artist": "A", "text": "w", "source": "web"}
        with mock.patch.object(songtext, "match", return_value=None), mock.patch.object(songtext, "from_web", mock.AsyncMock(return_value=web)):
            self.assertEqual(asyncio.run(songtext.find("crea una canzone di Brano"))["source"], "web")

    def run_enrich(self, found, spec):
        with mock.patch.object(service, "background", lambda coro: coro.close()):
            project = service.create("crea una canzone blues di Brano in versione inglese")
        translated = mock.AsyncMock(return_value="one two\n\nthree four")
        with mock.patch.object(service.composer, "plan", mock.AsyncMock(return_value=spec)), \
                mock.patch.object(service.songtext, "find", mock.AsyncMock(return_value=found)), \
                mock.patch.object(service.lyr, "translate", translated), \
                mock.patch("agenti.voices.synthesis.synthesize", mock.AsyncMock(return_value=b"RIFF" + b"\x00" * 40)):
            asyncio.run(service._enrich(project["id"], "crea una canzone blues di Brano in versione inglese"))
        return project["id"]

    def test_enrich_translates_library_lyrics(self):
        found = {"id": 5, "title": "Brano", "artist": "Artista", "text": "uno due\n\ntre quattro", "source": "library"}
        pid = self.run_enrich(found, {"genre": "blues", "lang": "en", "vocals": True, "reference": True, "mood": "", "title": "Blues", "bars": 16})
        saved = store.load(pid)
        self.assertEqual(service.status(pid)["notice"], "lyrics_from_library")
        self.assertEqual(saved["lyrics"]["translations"]["en"], "one two\n\nthree four")
        self.assertTrue(any(t["role"] == "vocal" for t in saved["tracks"]))

    def test_enrich_never_invents_lyrics_of_a_named_song(self):
        pid = self.run_enrich(None, {"genre": "blues", "lang": "en", "vocals": True, "reference": True, "mood": "", "title": "Blues", "bars": 16, "lyrics": "own words\n\nmore words"})
        self.assertEqual(service.status(pid)["notice"], "lyrics_not_found")
        saved = store.load(pid)
        self.assertEqual(saved["lyrics"]["text"], "")
        self.assertFalse(any(t["role"] == "vocal" for t in saved["tracks"]))
