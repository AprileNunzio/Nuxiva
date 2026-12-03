import importlib.util
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.home_assistant import home

BASE = Path(__file__).resolve().parents[1] / "agenti" / "domotica" / "home_assistant" / "widget"


def load(name: str):
    spec = importlib.util.spec_from_file_location(f"{name}_home_care_test", BASE / name / "source.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def brain(entities: dict, states: dict, areas: dict):
    return SimpleNamespace(entities=entities, states=states, areas={a: {"name": a.title()} for a in areas}, area_entities=areas)


class HazardTest(unittest.TestCase):
    def test_gas_outranks_leak_and_quiet_sensors_hide_it(self):
        src = load("home_hazard")
        ents = {"binary_sensor.leak": {"domain": "binary_sensor", "device_class": "moisture", "name": "Perdita"},
                "binary_sensor.gas": {"domain": "binary_sensor", "device_class": "gas", "name": "Gas"},
                "binary_sensor.door": {"domain": "binary_sensor", "device_class": "door", "name": "Porta"}}
        quiet = {"binary_sensor.leak": {"state": "off"}, "binary_sensor.gas": {"state": "off"}, "binary_sensor.door": {"state": "on"}}
        with mock.patch.object(home, "brain", brain(ents, quiet, {"cucina": ["binary_sensor.gas"]})):
            self.assertIsNone(src.source())
        loud = {**quiet, "binary_sensor.leak": {"state": "on"}, "binary_sensor.gas": {"state": "on"}}
        with mock.patch.object(home, "brain", brain(ents, loud, {"cucina": ["binary_sensor.gas"]})):
            data = src.source()
        self.assertEqual(data["level"], "danger")
        self.assertEqual([(x["kind"], x["area"]) for x in data["items"]], [("gas", "Cucina"), ("moisture", "")])


class HeatingWindowTest(unittest.TestCase):
    def test_only_rooms_heating_with_an_opening_open_for_a_while(self):
        src = load("heating_window")
        ents = {"climate.c": {"domain": "climate", "controllable": True}, "binary_sensor.w": {"domain": "binary_sensor", "device_class": "window", "name": "Finestra"}}
        heat = {"state": "heat", "attrs": {"hvac_action": "heating", "current_temperature": 19.46, "temperature": 21}}
        areas = {"camera": ["climate.c", "binary_sensor.w"]}
        with mock.patch.object(src.time, "time", return_value=10_000.0):
            with mock.patch.object(home, "brain", brain(ents, {"climate.c": heat, "binary_sensor.w": {"state": "on", "lc": 9_950.0}}, areas)):
                self.assertIsNone(src.source())
            with mock.patch.object(home, "brain", brain(ents, {"climate.c": {**heat, "attrs": {"hvac_action": "idle"}}, "binary_sensor.w": {"state": "on", "lc": 1.0}}, areas)):
                self.assertIsNone(src.source())
            with mock.patch.object(home, "brain", brain(ents, {"climate.c": heat, "binary_sensor.w": {"state": "on", "lc": 1.0}}, areas)):
                room = src.source()["rooms"][0]
        self.assertEqual((room["area"], room["mode"], room["current"], room["can_off"]), ("Camera", "heat", 19.5, True))


class ApplianceTest(unittest.TestCase):
    def test_cycle_is_recognised_from_power_and_short_bursts_are_ignored(self):
        src = load("appliance_cycle")
        track = {}
        src.step(track, 2000.0, 0.0)
        self.assertEqual(src.phase(track, 60.0), "")
        src.step(track, 80.0, 1800.0)
        self.assertEqual(src.phase(track, 1800.0), "running")
        src.step(track, 1.0, 3600.0)
        src.step(track, 1.0, 3600.0 + src.SETTLE)
        self.assertEqual(src.phase(track, 3700.0 + src.SETTLE), "done")
        self.assertEqual(track["ran"], 3600.0)
        self.assertEqual(src.phase(track, 3600.0 + src.SHOW_DONE + 1), "")
        kettle = {}
        src.step(kettle, 2000.0, 0.0)
        src.step(kettle, 0.0, 200.0)
        src.step(kettle, 0.0, 200.0 + src.SETTLE)
        self.assertEqual(src.phase(kettle, 400.0 + src.SETTLE), "")
        fridge = {}
        src.step(fridge, 90.0, 0.0)
        src.step(fridge, 0.0, 1500.0)
        src.step(fridge, 0.0, 1500.0 + src.SETTLE)
        self.assertEqual(src.phase(fridge, 1700.0 + src.SETTLE), "")

    def test_watts_reads_units_and_rejects_garbage(self):
        src = load("appliance_cycle")
        ent = {"domain": "sensor", "device_class": "power"}
        self.assertEqual(src._watts(ent, {"state": "1.5", "attrs": {"unit_of_measurement": "kW"}}), 1500.0)
        self.assertIsNone(src._watts(ent, {"state": "unavailable", "attrs": {"unit_of_measurement": "W"}}))
        self.assertIsNone(src._watts(ent, {"state": "12", "attrs": {"unit_of_measurement": "kWh"}}))


class VacuumMediaDoorbellTest(unittest.TestCase):
    def test_vacuum_shows_only_while_busy_and_error_wins(self):
        src = load("robot_vacuum")
        ents = {"vacuum.a": {"domain": "vacuum", "name": "A", "controllable": True}, "vacuum.b": {"domain": "vacuum", "name": "B"}}
        with mock.patch.object(home, "brain", brain(ents, {"vacuum.a": {"state": "docked"}, "vacuum.b": {"state": "idle"}}, {})):
            self.assertIsNone(src.source())
        busy = {"vacuum.a": {"state": "cleaning", "attrs": {"battery_level": 64.4}}, "vacuum.b": {"state": "error"}}
        with mock.patch.object(home, "brain", brain(ents, busy, {})):
            data = src.source()
        self.assertEqual((data["level"], data["items"][0]["id"], data["items"][1]["battery"], data["items"][1]["can_dock"]), ("error", "vacuum.b", 64, True))

    def test_media_lists_only_playing_players(self):
        src = load("house_media")
        ents = {"media_player.tv": {"domain": "media_player", "name": "TV"}, "media_player.cassa": {"domain": "media_player", "name": "Cassa"}}
        states = {"media_player.tv": {"state": "playing", "attrs": {"media_title": "Notizie", "volume_level": 0.224}}, "media_player.cassa": {"state": "paused"}}
        with mock.patch.object(home, "brain", brain(ents, states, {"salotto": ["media_player.tv"]})):
            data = src.source()
        self.assertEqual([(x["title"], x["area"], x["volume"]) for x in data["items"]], [("Notizie", "Salotto", 22)])
        with mock.patch.object(home, "brain", brain(ents, {**states, "media_player.tv": {"state": "idle"}}, {})):
            self.assertIsNone(src.source())

    def test_doorbell_rings_for_three_minutes(self):
        src = load("doorbell_ring")
        ents = {"event.porta": {"domain": "event", "device_class": "doorbell", "name": "Porta"}}
        with mock.patch.object(src.time, "time", return_value=1_800_000_100.0):
            with mock.patch.object(home, "brain", brain(ents, {"event.porta": {"state": "2027-01-15T07:00:00+00:00"}}, {})):
                self.assertIsNone(src.source())
            at = src.datetime.fromtimestamp(1_800_000_000.0).astimezone().isoformat()
            with mock.patch.object(home, "brain", brain(ents, {"event.porta": {"state": at}}, {})):
                self.assertEqual(src.source()["items"][0]["name"], "Porta")
            with mock.patch.object(home, "brain", brain(ents, {"event.porta": {"state": "unknown"}}, {})):
                self.assertIsNone(src.source())


class ChargePlantUpdateTest(unittest.TestCase):
    def test_charging_reads_battery_of_the_same_device(self):
        src = load("charging_now")
        ents = {"binary_sensor.c": {"domain": "binary_sensor", "device_class": "battery_charging", "device_id": "d1", "name": "C"},
                "sensor.b": {"domain": "sensor", "device_class": "battery", "device_id": "d1"}}
        b = brain(ents, {"binary_sensor.c": {"state": "on"}, "sensor.b": {"state": "100"}}, {})
        b.devices = {"d1": {"name": "Telefono", "entities": ["binary_sensor.c", "sensor.b"]}}
        with mock.patch.object(home, "brain", b):
            data = src.source()
        self.assertEqual((data["level"], data["items"][0]["name"], data["items"][0]["pct"]), ("full", "Telefono", 100))
        b.states["binary_sensor.c"] = {"state": "off"}
        with mock.patch.object(home, "brain", b):
            self.assertIsNone(src.source())

    def test_plant_problems_are_parsed_without_free_text(self):
        src = load("plant_care")
        self.assertEqual(src.problems("moisture low, brightness high; <b>x</b>"), [{"kind": "moisture", "way": "low"}, {"kind": "brightness", "way": "high"}])
        ents = {"plant.a": {"domain": "plant", "name": "Ficus"}, "plant.b": {"domain": "plant", "name": "Basilico"}}
        states = {"plant.a": {"state": "problem", "attrs": {"problem": "illuminance low"}}, "plant.b": {"state": "problem", "attrs": {"problem": "moisture low", "moisture": "12.04"}}}
        with mock.patch.object(home, "brain", brain(ents, states, {})):
            data = src.source()
        self.assertEqual((data["level"], data["items"][0]["name"], data["items"][0]["moisture"], data["items"][1]["issues"]), ("thirsty", "Basilico", 12.0, [{"kind": "brightness", "way": "low"}]))

    def test_only_fresh_updates_are_news(self):
        src = load("device_updates")
        ents = {"update.a": {"domain": "update", "name": "A"}, "update.b": {"domain": "update", "name": "B"}}
        with mock.patch.object(src.time, "time", return_value=1_000_000.0):
            states = {"update.a": {"state": "on", "lc": 990_000.0, "attrs": {"installed_version": "1", "latest_version": "2", "title": "Router"}},
                      "update.b": {"state": "on", "lc": 1.0}}
            with mock.patch.object(home, "brain", brain(ents, states, {})):
                data = src.source()
            self.assertEqual(([x["name"] for x in data["items"]], data["older"]), (["Router"], 1))
            with mock.patch.object(home, "brain", brain(ents, {"update.a": {"state": "off"}, "update.b": {"state": "on", "lc": 1.0}}, {})):
                self.assertIsNone(src.source())


class WaterOfflineTest(unittest.TestCase):
    def test_flow_must_be_continuous_and_night_is_stricter(self):
        src = load("water_flow")
        self.assertEqual(src.track("m", 0.5, 0.0), 0.0)
        self.assertEqual(src.track("m", 0.5, 1000.0), 1000.0)
        self.assertTrue(src.suspicious(1000.0, 3))
        self.assertFalse(src.suspicious(1000.0, 14))
        self.assertEqual(src.track("m", 0.0, 1100.0), 0.0)
        self.assertEqual(src.track("m", 0.5, 1200.0), 0.0)
        self.assertEqual(src._flow({"domain": "sensor", "device_class": "volume_flow_rate"}, {"state": "0.06", "attrs": {"unit_of_measurement": "m³/h"}}), 1.0)

    def test_offline_needs_ha_online_and_a_grace_period(self):
        src = load("devices_offline")
        ents = {"lock.porta": {"domain": "lock", "name": "Porta"}, "camera.g": {"domain": "camera", "name": "Giardino"}, "light.x": {"domain": "light", "name": "X"}}
        states = {"lock.porta": {"state": "unavailable", "lc": 1.0}, "camera.g": {"state": "unavailable", "lc": 1.0}, "light.x": {"state": "unavailable", "lc": 1.0}}
        b = brain(ents, states, {})
        b.online = True
        with mock.patch.object(home, "brain", b):
            data = src.source()
        self.assertEqual((data["level"], [x["name"] for x in data["items"]]), ("critical", ["Porta", "Giardino"]))
        b.online = False
        with mock.patch.object(home, "brain", b):
            self.assertIsNone(src.source())
        b.online = True
        with mock.patch.object(src.time, "time", return_value=100.0), mock.patch.object(home, "brain", b):
            self.assertIsNone(src.source())


class AwningRoomLeftOnTest(unittest.TestCase):
    def test_awning_only_when_open_and_weather_turns(self):
        src = load("awning_weather")
        ents = {"cover.t": {"domain": "cover", "device_class": "awning", "name": "Tenda", "controllable": True}}
        b = brain(ents, {"cover.t": {"state": "open"}}, {})
        with mock.patch.object(home, "brain", b), mock.patch.object(src, "_risk", return_value=""):
            self.assertIsNone(src.source())
        with mock.patch.object(home, "brain", b), mock.patch.object(src, "_risk", return_value="wind"):
            self.assertEqual(src.source()["level"], "wind")
        with mock.patch.object(home, "brain", brain(ents, {"cover.t": {"state": "closed"}}, {})), mock.patch.object(src, "_risk", return_value="rain"):
            self.assertIsNone(src.source())

    def test_room_temperature_needs_an_indoor_signal(self):
        src = load("room_temperature")
        self.assertEqual((src.verdict(16.0, 14), src.verdict(16.0, 2), src.verdict(29.0, 14)), ("cold", "", "hot"))
        ents = {"sensor.t1": {"domain": "sensor", "device_class": "temperature"}, "binary_sensor.m": {"domain": "binary_sensor", "device_class": "motion"},
                "sensor.t2": {"domain": "sensor", "device_class": "temperature"}}
        states = {"sensor.t1": {"state": "30"}, "sensor.t2": {"state": "35"}, "binary_sensor.m": {"state": "off"}}
        with mock.patch.object(home, "brain", brain(ents, states, {"studio": ["sensor.t1", "binary_sensor.m"], "giardino": ["sensor.t2"]})):
            data = src.source()
        self.assertEqual([(r["area"], r["state"]) for r in data["rooms"]], [("Studio", "hot")])

    def test_left_on_waits_until_everyone_is_out(self):
        src = load("left_on")
        self.assertIsNone(src.away_since([{"home": True, "since": 1.0}, {"home": False, "since": 2.0}]))
        self.assertEqual(src.away_since([{"home": False, "since": 1.0}, {"home": False, "since": 5.0}]), 5.0)
        ents = {"light.a": {"domain": "light", "name": "Cucina", "controllable": True}, "switch.frigo": {"domain": "switch", "name": "Frigo"}}
        b = brain(ents, {"light.a": {"state": "on"}, "switch.frigo": {"state": "on"}}, {})
        b.people_home = lambda: [{"home": False, "since": 1.0}]
        with mock.patch.object(home, "brain", b):
            data = src.source()
        self.assertEqual([x["id"] for x in data["items"]], ["light.a"])
        b.people_home = lambda: [{"home": False, "since": src.time.time()}]
        with mock.patch.object(home, "brain", b):
            self.assertIsNone(src.source())
