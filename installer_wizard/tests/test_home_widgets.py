import importlib.util
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.home_assistant import home

BASE = Path(__file__).resolve().parents[1] / "agenti" / "domotica" / "home_assistant" / "widget"


def load(name: str):
    spec = importlib.util.spec_from_file_location(f"{name}_source_test", BASE / name / "source.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def brain(states: dict, entities: dict, occupied=(), sensed=True, people=()):
    return SimpleNamespace(
        entities=entities, states=states, occupied=list(occupied),
        areas={"salotto": {"name": "Salotto"}, "cucina": {"name": "Cucina"}},
        area_entities={"salotto": [e for e, v in entities.items() if v.get("area_id") == "salotto"],
                       "cucina": [e for e, v in entities.items() if v.get("area_id") == "cucina"]},
        room_status=lambda aid: {"has_sensors": sensed}, people_home=lambda: list(people))


def light(area: str) -> dict:
    return {"name": "Lampada", "domain": "light", "area_id": area, "controllable": True}


class LightsTest(unittest.TestCase):
    def test_hidden_when_all_off_and_waste_when_room_empty(self):
        src = load("home_lights")
        ents = {"light.a": light("salotto"), "light.b": light("cucina"), "scene.cena": {"name": "Cena", "domain": "scene", "controllable": True}}
        off = {"light.a": {"state": "off"}, "light.b": {"state": "off"}, "scene.cena": {"state": "scening"}}
        with mock.patch.object(home, "brain", brain(off, ents)):
            self.assertIsNone(src.source())
        on = {**off, "light.a": {"state": "on", "attrs": {"brightness": 128}}}
        with mock.patch.object(home, "brain", brain(on, ents, occupied=[])):
            out = src.source()
        self.assertEqual(out["level"], "waste")
        self.assertEqual(out["rooms"][0]["lights"][0]["level"], 50)
        self.assertEqual(out["scenes"], [{"id": "scene.cena", "name": "Cena"}])
        with mock.patch.object(home, "brain", brain(on, ents, occupied=["salotto"])):
            self.assertEqual(src.source()["level"], "on")


class EntranceTest(unittest.TestCase):
    def test_open_door_and_unlocked_lock_become_alert_when_nobody_home(self):
        src = load("home_entrance")
        ents = {"binary_sensor.porta": {"name": "Porta", "domain": "binary_sensor", "device_class": "door", "area_id": "salotto"},
                "lock.ingresso": {"name": "Ingresso", "domain": "lock", "controllable": True, "area_id": "salotto"}}
        closed = {"binary_sensor.porta": {"state": "off"}, "lock.ingresso": {"state": "locked"}}
        with mock.patch.object(home, "brain", brain(closed, ents)):
            self.assertIsNone(src.source())
        opened = {"binary_sensor.porta": {"state": "on", "lc": 10}, "lock.ingresso": {"state": "unlocked", "lc": 20}}
        with mock.patch.object(home, "brain", brain(opened, ents, people=[{"home": False}])), mock.patch.object(src, "_night", return_value=False):
            out = src.source()
        self.assertEqual(out["level"], "alert")
        self.assertEqual(out["items"][0]["kind"], "lock")
        self.assertTrue(out["items"][0]["can_lock"])
        with mock.patch.object(home, "brain", brain(opened, ents, people=[{"home": True}])), mock.patch.object(src, "_night", return_value=False):
            self.assertEqual(src.source()["level"], "info")


if __name__ == "__main__":
    unittest.main()
