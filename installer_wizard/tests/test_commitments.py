import asyncio
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

from state import store

from agenti.automations.bus import bus
from agenti.automations.engine import engine
from agenti.automations.fixed import FIXED
from agenti.automations.library import library
from agenti.automations.steward import FAILURE_LIMIT, steward
from agenti.tasks import commitments, promises
from agenti.tasks import registry as registry_module
from agenti.tasks.registry import registry


def widget_source():
    import importlib.util
    path = Path(__file__).resolve().parents[1] / "agenti/cognizione/tasks/widget/active_tasks/source.py"
    spec = importlib.util.spec_from_file_location("active_tasks_source_test", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.source


class FakeDesk:
    def __init__(self) -> None:
        self.widgets = {"viewer_3d": {}, "notice": {}}
        self.shown: list[tuple[str, dict, dict]] = []

    def show(self, wid, data=None, **kw):
        self.shown.append((wid, data or {}, kw))

    def hide(self, *args, **kw):
        return None


async def settle(timeout: float = 4.0) -> None:
    for _ in range(int(timeout / 0.05)):
        await asyncio.sleep(0.05)
        if not engine.active:
            return


class CommitmentTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        patcher = mock.patch.object(registry_module, "FILE", Path(tmp.name) / "tasks.json")
        patcher.start()
        self.addCleanup(patcher.stop)
        registry._items = None
        store.phase = "READY"
        for k in list(library.items):
            library.remove(k)
        engine.recent.clear()
        steward.journal.clear()
        steward.nudged.clear()
        steward.failures.clear()
        self.desk = FakeDesk()
        desk_patch = mock.patch.object(commitments, "_desk", lambda: self.desk)
        desk_patch.start()
        self.addCleanup(desk_patch.stop)
        quiet_patch = mock.patch.object(bus.states, "quiet", lambda: False)
        quiet_patch.start()
        self.addCleanup(quiet_patch.stop)

    def test_promise_shows_progress_then_delivers_preview(self):
        asyncio.run(self._deliver_ok())

    async def _deliver_ok(self):
        gate = asyncio.Event()

        async def work(progress):
            progress("design", 0.3)
            await gate.wait()
            progress("export", 0.9)
            return {"summary": "Ecco Sfera in 3D.", "result": {"widget": "viewer_3d", "data": {"id": "sfera-1"}, "key": "model:sfera-1"}}

        task_id = commitments.promise("model3d", "sfera", "models3d", work, {"design": "Progetto", "export": "Esporto"})
        temporary = library.of_kind("temporary")
        self.assertEqual(len(temporary), 1)
        self.assertEqual(temporary[0]["task"], task_id)
        self.assertTrue(temporary[0]["once"])
        await asyncio.sleep(0.05)
        row = registry.get(task_id)
        self.assertEqual((row["state"], row["stage"], row["progress"]), ("running", "Progetto", 0.3))
        live = widget_source()()
        self.assertEqual(live["tasks"][0]["progress"], 30)
        gate.set()
        await asyncio.sleep(0.1)
        await settle()
        self.assertEqual(registry.get(task_id)["state"], "done")
        wid, data, kw = self.desk.shown[-1]
        self.assertEqual((wid, data["id"], data["speak"], kw["key"]), ("viewer_3d", "sfera-1", "Ecco Sfera in 3D.", "model:sfera-1"))
        self.assertTrue(data["announce"])
        self.assertEqual(library.of_kind("temporary"), [])
        self.assertEqual(steward.journal[0]["action"], "consegnata e rimossa")

    def test_failure_is_reported_with_retry_offer(self):
        asyncio.run(self._deliver_fail())

    async def _deliver_fail(self):
        async def work(progress):
            raise ValueError("cervello occupato")

        task_id = commitments.promise("model3d", "vaso", "models3d", work, {"design": "Progetto"})
        await asyncio.sleep(0.1)
        await settle()
        self.assertEqual(registry.get(task_id)["state"], "error")
        wid, data, _ = self.desk.shown[-1]
        self.assertEqual((wid, data["level"]), ("notice", "warn"))
        self.assertIn("riprovo", data["text"])
        self.assertEqual(library.of_kind("temporary"), [])

    def test_sweep_resumes_delivery_after_restart(self):
        asyncio.run(self._restart())

    async def _restart(self):
        task_id = registry.start("model3d", "lampada", "models3d")
        steward.watch(task_id, "lampada")
        registry.fail(task_id, "interrupted")
        engine.sweep()
        await asyncio.sleep(0.1)
        await settle()
        _, data, _ = self.desk.shown[-1]
        self.assertIn("riavvio", data["text"])
        self.assertEqual(library.of_kind("temporary"), [])

    def test_expired_temporary_is_removed_and_fixed_are_seeded(self):
        task_id = registry.start("model3d", "sedia", "models3d")
        a = steward.watch(task_id, "sedia")
        steward.sweep(set(), now=a["expires"] + 1)
        self.assertNotIn(a["id"], library.items)
        self.assertEqual({x["id"] for x in library.of_kind("system")}, {f["id"] for f in FIXED})
        copy = library.duplicate(FIXED[0]["id"])
        self.assertEqual(copy["kind"], "user")

    def test_steward_disables_automation_that_keeps_failing(self):
        a = library.add({"name": "Rotta", "triggers": [{"type": "manual"}], "actions": [{"type": "log", "text": "x"}]})
        for _ in range(FAILURE_LIMIT):
            steward.after_run(library.items[a["id"]], "errore")
        self.assertFalse(library.items[a["id"]]["enabled"])

    def test_unbacked_promise_is_made_honest(self):
        since = time.time()
        out = promises.honest({"reply": "Certo! Sto progettando la sfera, te la mostro appena è pronta."}, since)
        self.assertNotIn("appena", out["reply"])
        self.assertIn("Non ho avviato", out["reply"])
        registry.start("model3d", "sfera", "models3d")
        kept = promises.honest({"reply": "Te la mostro appena è pronta."}, since)
        self.assertEqual(kept["reply"], "Te la mostro appena è pronta.")
        plain = promises.honest({"reply": "La capitale è Roma."}, time.time() + 5)
        self.assertEqual(plain["reply"], "La capitale è Roma.")

    def test_models3d_request_becomes_tracked_job(self):
        asyncio.run(self._models3d())

    async def _models3d(self):
        from agenti.models3d import commands, generator
        with mock.patch.object(commands, "_work", lambda subject, prompt: self._fake_work(prompt)):
            reply, _ = await commands.answer("crea una sfera 3d realistica")
            await asyncio.sleep(0.1)
            await settle()
        self.assertIn("anche se nel frattempo parliamo d'altro", reply)
        row = registry.rows()[0]
        self.assertEqual((row["title"], row["detail"], row["state"]), ("sfera", "sfera (realistica)", "done"))
        self.assertTrue(generator)

    def _fake_work(self, prompt):
        async def work(progress):
            progress("design", 0.5)
            return {"summary": f"Pronto {prompt}"}
        return work


if __name__ == "__main__":
    unittest.main()
