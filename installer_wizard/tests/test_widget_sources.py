import json
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from agenti.desktop import manifest
from agenti.desktop.widget_catalog import attach_sources
from agenti.tasks.timers import Timers

MESH = Path(__file__).resolve().parents[1] / "agenti" / "infrastruttura" / "nodes" / "widget" / "mesh_nodes" / "source.py"
AGENDA = Path(__file__).resolve().parents[1] / "agenti" / "comunicazione" / "google" / "widget" / "day_agenda" / "source.py"


def _module(path: Path):
    import importlib.util
    spec = importlib.util.spec_from_file_location("agenda_source_test", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


class TimersTest(unittest.TestCase):
    def test_timer_rings_once_and_then_disappears(self):
        t = Timers()
        t.add(60, "Pasta\x00", now=1000)
        items, rang = t.tick(1030)
        self.assertEqual(rang, [])
        self.assertEqual(items[0]["label"], "Pasta")
        items, rang = t.tick(1061)
        self.assertEqual(len(rang), 1)
        self.assertTrue(items[0]["done"])
        self.assertEqual(t.tick(1062)[1], [])
        self.assertEqual(t.tick(1300)[0], [])

    def test_invalid_durations_and_too_many_timers_are_refused(self):
        t = Timers()
        for bad in (0, -5, 10 ** 9, True, "60"):
            with self.assertRaises(ValueError):
                t.add(bad)
        for _ in range(12):
            t.add(60)
        with self.assertRaises(OverflowError):
            t.add(60)

    def test_cancel_by_label_or_all(self):
        t = Timers()
        t.add(60, "pasta", now=0)
        t.add(60, "lavatrice", now=0)
        self.assertEqual(t.cancel("PASTA", now=1), 1)
        self.assertEqual(t.cancel("", now=1), 1)
        self.assertEqual(t.tick(2)[0], [])


class TimerOwnerTest(unittest.TestCase):
    def test_each_person_sees_and_stops_only_their_own_timers(self):
        t = Timers()
        t.add(60, "pasta", now=0, owner="user:nunzio")
        t.add(60, "lavatrice", now=0, owner="display:abc")
        t.add(60, "forno", now=0)
        self.assertEqual(t.cancel("", now=1, owner="display:abc"), 2)
        left = {i["label"] for i in t.tick(2)[0]}
        self.assertEqual(left, {"pasta"})

    def test_widget_is_published_once_per_owner(self):
        import importlib
        from unittest import mock
        source = importlib.import_module("agenti.tasks.widget.timers.source")
        shown, hidden = [], []
        fake = mock.Mock(instances={"timers:display:old": {"id": "timers", "data": {}}})
        fake.show.side_effect = lambda wid, data, key, ttl, owner: shown.append((key, owner, len(data["timers"])))
        fake.hide.side_effect = lambda key: hidden.append(key)
        items = [{"id": "a", "label": "pasta", "start": 0, "end": 60, "done": False, "owner": "user:nunzio"},
                 {"id": "b", "label": "forno", "start": 0, "end": 60, "done": False, "owner": None}]
        with mock.patch("agenti.desktop.desk.desk", fake):
            source.publish(items)
        self.assertEqual(sorted(shown), [("timers:casa", None, 1), ("timers:user:nunzio", "user:nunzio", 1)])
        self.assertEqual(hidden, ["timers:display:old"])


class SourcesTest(unittest.TestCase):
    def _widget(self, root: Path, wid: str, code: str | None, system: bool) -> dict:
        folder = root / wid
        folder.mkdir()
        (folder / "widget.js").write_text("", encoding="utf-8")
        if code is not None:
            (folder / "source.py").write_text(code, encoding="utf-8")
        m = {"id": wid, "name": wid}
        manifest.normalize(m, folder, (root,) if system else ())
        return m

    def test_only_system_widgets_get_their_colocated_source(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            found = {"sys": self._widget(root, "sys", "def source():\n    return {'ok': 1}\n", True)}
            user_root = Path(tempfile.mkdtemp(dir=tmp))
            found["usr"] = self._widget(user_root, "usr", "def source():\n    raise SystemExit\n", False)
            sources = {}
            attach_sources(found, sources)
            self.assertEqual(sources["sys"](), {"ok": 1})
            self.assertEqual(found["sys"]["bind"], "sys")
            self.assertNotIn("usr", sources)
            self.assertNotIn("bind", found["usr"])

    def test_broken_source_is_skipped(self):
        with tempfile.TemporaryDirectory() as tmp:
            found = {"bad": self._widget(Path(tmp), "bad", "raise RuntimeError('x')\n", True)}
            sources = {}
            with self.assertLogs("nuxiva.widgets", "ERROR"):
                attach_sources(found, sources)
            self.assertEqual(sources, {})

    def test_levels_are_sanitized(self):
        levels = manifest.clean_levels({"ok": {"priority": 500, "tone": "pink", "ttl": -1, "essential": True}, "Bad!": {}, "x": 3})
        self.assertEqual(levels, {"ok": {"priority": 100, "essential": True}})
        self.assertEqual(manifest.level_of({"levels": levels}, {"level": "ok"}), ("ok", levels["ok"]))
        self.assertEqual(manifest.level_of({"levels": levels}, {"level": "nope"}), (None, {}))


class AgendaTest(unittest.TestCase):
    def test_titles_are_hidden_when_not_alone_and_past_events_dropped(self):
        agenda = _module(AGENDA)
        events = [{"title": "Cliente", "where": "Via Roma", "start": "2026-12-01T10:00:00+00:00", "end": "2026-12-01T11:00:00+00:00", "kind": "appointment"},
                  {"title": "Vecchio", "start": "2026-11-30T10:00:00+00:00", "end": "2026-11-30T11:00:00+00:00"}]
        now = 1796121000.0
        shared = agenda._items(events, now, private=False)
        self.assertEqual(len(shared), 1)
        self.assertEqual((shared[0]["title"], shared[0]["where"]), ("", ""))
        self.assertTrue(agenda._items(events, now, private=True)[0]["now"])
        self.assertEqual(json.loads(json.dumps(shared))[0]["kind"], "appointment")


class MeshTest(unittest.TestCase):
    def test_offline_node_turns_the_widget_to_alert(self):
        mesh = _module(MESH)
        nodes = [{"id": "a", "name": "Sala", "online": True, "type": "display", "metrics": {"cpu": 12.34, "bad": "x"}},
                 {"id": "b", "name": "Garage", "online": False, "type": "weird"}]
        with mock.patch("agenti.nodes.registry.registry.listing", return_value=nodes):
            data = mesh.source()
        self.assertEqual((data["level"], data["online"], data["total"]), ("alert", 1, 2))
        self.assertEqual(data["nodes"][0]["metrics"], {"cpu": 12.3})
        self.assertEqual(data["nodes"][1]["type"], "other")
        with mock.patch("agenti.nodes.registry.registry.listing", return_value=nodes[:1]):
            self.assertEqual(mesh.source()["level"], "calm")
        with mock.patch("agenti.nodes.registry.registry.listing", return_value=[]):
            self.assertIsNone(mesh.source())


if __name__ == "__main__":
    unittest.main()
