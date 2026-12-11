import asyncio
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

from fastapi import FastAPI
from fastapi.testclient import TestClient

from agenti.brain.llm import BrainUnavailable
from agenti.musicstudio import api, catalog, composer, expert, generator, agent, broadcast, edits, service, store
from agenti.tasks import registry as registry_module
from agenti.tasks.registry import registry
from tests.musicstudio_sandbox import Sandbox


def silence(seconds: float) -> bytes:
    import io
    import wave
    buffer = io.BytesIO()
    with wave.open(buffer, "wb") as clip:
        clip.setnchannels(1)
        clip.setsampwidth(2)
        clip.setframerate(8000)
        clip.writeframes(b"\x00\x00" * int(8000 * seconds))
    return buffer.getvalue()


class VocalFitTest(unittest.TestCase):
    def test_lines_become_beat_aligned_clips(self):
        project = generator.arrange({"genre": "pop", "seed": 1, "bars": 32})
        clips = generator.lyric_clips(project, "uno\ndue\ntre\nquattro\n\ncinque\nsei", "it", "")
        self.assertGreaterEqual(len(clips), 5)
        self.assertTrue(all(c["vocal"]["text"] and c["length"] >= 0.5 for c in clips))
        self.assertEqual(clips[0]["start"], min(c["start"] for c in clips))
        self.assertLessEqual(max(abs(c["vocal"]["pitch"]) for c in clips), 5)

    def test_speed_is_raised_to_fit_the_slot(self):
        calls = []

        async def synth(text, voice, speed, lang, pitch):
            calls.append(speed)
            return silence(4.0 / speed)

        vocal = {"text": "x", "lang": "it", "voice": "", "speed": 1.0, "pitch": 0, "asset": ""}
        with mock.patch("agenti.voices.synthesis.synthesize", synth):
            asyncio.run(service.sing(vocal, 2.5))
        self.assertEqual(len(calls), 2)
        self.assertGreater(vocal["speed"], 1.5)

    def test_short_line_is_left_natural(self):
        async def synth(text, voice, speed, lang, pitch):
            return silence(1.0)

        vocal = {"text": "x", "lang": "it", "voice": "", "speed": 1.0, "pitch": 0, "asset": ""}
        with mock.patch("agenti.voices.synthesis.synthesize", synth):
            asyncio.run(service.sing(vocal, 3.0))
        self.assertEqual(vocal["speed"], 1.0)


class ExpertTest(unittest.TestCase):
    def test_restyle_keeps_vocals_when_meter_matches(self):
        project = generator.arrange({"genre": "pop", "seed": 2})
        project["tracks"].append(generator.vocal_track(project, "uno\n\ndue", "it"))
        done = edits.apply(project, [{"op": "restyle", "genre": "house"}])
        self.assertEqual(done, [{"op": "restyle", "target": "house"}])
        self.assertEqual((project["genre"], project["beats"]), ("house", 4))
        self.assertTrue(any(t["role"] == "vocal" for t in project["tracks"]))
        edits.apply(project, [{"op": "restyle", "genre": "waltz"}])
        self.assertEqual(project["beats"], 3)
        self.assertFalse(any(t["role"] == "vocal" for t in project["tracks"]))
        self.assertEqual(edits.apply(project, [{"op": "restyle", "genre": "nope"}]), [])

    def test_brief_and_blend(self):
        self.assertIn("napoletana", expert.brief("serenata napoletana con mandolino"))
        self.assertEqual(expert.blend("blues", "flamenco")["lead"], "lead_oud")
        self.assertEqual(expert.blend("blues", "blues"), {})

    def test_plan_fusion(self):
        data = {"title": "Fusione", "genre": "blues", "second_genre": "flamenco", "tempo": 90, "roles": ["drums", "bass", "lead"]}
        with mock.patch.object(composer, "generate", mock.AsyncMock(return_value=data)):
            spec = asyncio.run(composer.plan("blues flamenco"))
        self.assertEqual(spec["instruments"]["lead"], "lead_oud")


class AgentTest(Sandbox):
    def test_chat_applies_ops(self):
        project = generator.arrange({"genre": "blues", "seed": 3})
        store.save(project)
        reply = {"reply": "Ecco il riverbero.", "ops": [{"op": "add_effect", "track": "lead", "type": "reverb"}, {"op": "set_track", "track": "drums", "volume": 0.4}]}
        with mock.patch.object(agent, "generate", mock.AsyncMock(return_value=reply)):
            result = asyncio.run(agent.chat(project["id"], "più riverbero alla chitarra e batteria piano", []))
        self.assertEqual(len(result["applied"]), 2)
        saved = store.load(project["id"])
        self.assertEqual(edits.find(saved, "drums")["volume"], 0.4)
        self.assertIn("reverb", [e["type"] for e in edits.find(saved, "lead")["effects"]])

    def test_chat_endpoint_without_brain(self):
        project = generator.arrange({"genre": "blues", "seed": 3})
        store.save(project)
        app = FastAPI()
        app.dependency_overrides[api.require_admin] = lambda: "admin"
        app.include_router(api.admin_routes)
        with mock.patch.object(agent, "generate", mock.AsyncMock(side_effect=BrainUnavailable("off"))):
            code = TestClient(app).post(f"/api/musicstudio/projects/{project['id']}/chat", json={"message": "ciao"}).status_code
        self.assertEqual(code, 503)


class BroadcastTest(Sandbox):
    def setUp(self):
        super().setUp()
        self.project = generator.arrange({"genre": "pop", "seed": 6})
        store.save(self.project)
        self.devices = {"cast:a": {"id": "cast:a", "kind": "cast", "name": "Salotto"}, "dlna:b": {"id": "dlna:b", "kind": "dlna", "name": "Cucina"},
                        "dlna:s1": {"id": "dlna:s1", "kind": "sonos", "name": "Sonos 1", "uuid": "RINCON_AAAAAA01400"},
                        "dlna:s2": {"id": "dlna:s2", "kind": "sonos", "name": "Sonos 2", "uuid": "RINCON_BBBBBB01400"}}

    def run_cast(self, requested, everyone=False):
        calls = []

        async def start(device_id, user, ids, index, start, base, repeat="off"):
            calls.append(("start", device_id))
            return {"state": "playing"}

        async def call(device, kind, action, arguments=None):
            calls.append((action, device["id"], (arguments or {}).get("CurrentURI")))
            return {}

        fake = types.SimpleNamespace(devices=self.devices, start=start, device=lambda d: self.devices[d])

        store.set_published(self.project["id"], "x.wav")
        with mock.patch.object(broadcast, "outputs", fake), mock.patch.object(broadcast.dlna, "call", call), mock.patch.object(broadcast.library, "ensure_indexed", return_value=7):
            rows = asyncio.run(broadcast.cast(self.project["id"], requested, everyone, "admin", "http://x"))
        return rows, calls

    def test_sonos_are_grouped_natively(self):
        rows, calls = self.run_cast(["dlna:s1", "dlna:s2"])
        self.assertEqual([r["role"] for r in rows], ["leader", "follower"])
        self.assertIn(("SetAVTransportURI", "dlna:s2", "x-rincon:RINCON_AAAAAA01400"), calls)

    def test_everyone_mixes_kinds(self):
        rows, calls = self.run_cast([], True)
        self.assertEqual(sorted(r["device"] for r in rows if r["role"] == "sync"), ["cast:a", "dlna:b"])
        self.assertEqual(len(rows), 4)

    def test_requires_render_and_devices(self):
        with mock.patch.object(broadcast.library, "ensure_indexed", return_value=None):
            with self.assertRaises(LookupError):
                asyncio.run(broadcast.cast(self.project["id"], ["cast:a"], False, "admin", "http://x"))
        with self.assertRaises(ValueError):
            with mock.patch.object(broadcast, "outputs", mock.Mock(devices={})), mock.patch.object(broadcast.library, "ensure_indexed", return_value=3):
                asyncio.run(broadcast.cast(self.project["id"], [], False, "admin", "http://x"))

    def test_latency_learning(self):
        device = {"id": "cast:a", "kind": "cast"}
        broadcast.latency.clear()
        broadcast.learn(device, 2.0)
        broadcast.learn(device, 1.0)
        self.assertAlmostEqual(broadcast.estimate(device), 1.6, places=2)


if __name__ == "__main__":
    unittest.main()


class RendererTest(unittest.TestCase):
    def test_every_genre_renders_audible_audio(self):
        from agenti.musicstudio import renderer
        for genre in ("blues", "house", "bossa_nova"):
            with self.subTest(genre=genre):
                project = generator.arrange({"genre": genre, "seed": 3, "bars": 4})
                mix = renderer.mixdown(project)
                self.assertGreater(float(abs(mix).max()), 0.05)
                self.assertLessEqual(float(abs(mix).max()), 0.9)

    def test_all_effects_keep_length_and_stay_finite(self):
        import numpy as np
        from agenti.musicstudio import dsp_fx
        x = (np.random.default_rng(1).standard_normal((2, 22050)) * 0.1).astype(np.float32)
        for effect in catalog.EFFECTS:
            with self.subTest(effect=effect.id):
                params = {k: v.default for k, v in effect.knobs.items()}
                y = dsp_fx.chain(x, [{"type": effect.id, "on": True, "params": params}], 0.5)
                self.assertEqual(y.shape, x.shape)
                self.assertTrue(np.isfinite(y).all())

    def test_too_long_projects_are_refused(self):
        from agenti.musicstudio import renderer
        project = generator.arrange({"genre": "pop", "seed": 1, "bars": 8})
        project["tempo"] = 40
        project["bars"] = 256
        with self.assertRaises(renderer.RenderError):
            renderer.mixdown(project)


class TaskRegistryTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patch = mock.patch.object(registry_module, "FILE", Path(tmp.name) / "tasks.json")
        patch.start()
        self.addCleanup(patch.stop)
        registry._items = None
        self.addCleanup(setattr, registry, "_items", None)

    def test_lifecycle_and_offer(self):
        task = registry.start("song", "Blues", "musicstudio", "ref")
        registry.update(task, progress=0.4, stage="voices")
        registry.update(task, progress=0.1)
        self.assertEqual(registry.get(task)["progress"], 0.4)
        registry.finish(task, "ok", {"app": "musicstudio"}, {"question": "?", "actions": []})
        row = registry.get(task)
        self.assertEqual((row["state"], row["progress"], row["answered"]), ("done", 1.0, False))
        registry.answer(task)
        self.assertTrue(registry.get(task)["answered"])
        registry.update(task, progress=0.2)
        self.assertEqual(registry.get(task)["progress"], 1.0)

    def test_cancel_and_restart_marks_interrupted(self):
        a = registry.start("song", "A", "musicstudio")
        b = registry.start("song", "B", "musicstudio")
        self.assertTrue(registry.cancel(a))
        self.assertTrue(registry.is_cancelled(a))
        self.assertFalse(registry.cancel(a))
        registry._items = None
        self.assertEqual(registry.get(a)["state"], "cancelled")
        self.assertEqual((registry.get(b)["state"], registry.get(b)["error"]), ("error", "interrupted"))

    def test_api_snapshot_and_answer(self):
        from agenti.tasks import api as tasks_api
        task = registry.start("song", "Blues", "musicstudio")
        registry.finish(task, "ok", {}, {"question": "?", "actions": []})
        app = FastAPI()
        app.dependency_overrides[tasks_api.require_admin] = lambda: "admin"
        app.include_router(tasks_api.admin_routes)
        client = TestClient(app)
        body = client.get("/api/tasks").json()
        self.assertEqual((body["active"], body["waiting"]), (0, 1))
        self.assertEqual(client.post(f"/api/tasks/{task}/answer", json={"action": "listen"}).status_code, 200)
        self.assertEqual(client.get("/api/tasks").json()["waiting"], 0)
        self.assertEqual(client.post("/api/tasks/zzz/answer", json={}).status_code, 404)


class TaskVoiceTest(TaskRegistryTest):
    def test_status_question_lists_active_and_waiting(self):
        from agenti.tasks import commands as task_commands
        registry.start("song", "Blues di Napoli", "musicstudio")
        done = registry.start("song", "Lo-fi", "musicstudio")
        registry.finish(done, "ok", {}, {"question": "?", "actions": []})
        speech, _ = asyncio.run(task_commands.answer("a che punto sei?"))
        self.assertIn("Blues di Napoli", speech)
        self.assertIn("Vuoi ascoltarlo", speech)
        with self.assertRaises(LookupError):
            asyncio.run(task_commands.answer("che tempo fa"))
