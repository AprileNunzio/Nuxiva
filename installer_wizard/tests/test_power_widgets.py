import importlib.util
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.desktop.desk import Desk
from agenti.desktop.novelty import stable
from agenti.home_assistant import home

WIDGETS = Path(__file__).resolve().parents[1] / "agenti" / "domotica" / "home_assistant" / "widget"


def source(name: str):
    spec = importlib.util.spec_from_file_location(f"w_{name}", WIDGETS / name / "source.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module.source


def run(src, entities, states):
    brain = SimpleNamespace(entities=entities, states=states, areas={}, area_entities={})
    with mock.patch.object(home, "brain", brain):
        return src()


class PowerOutageTest(unittest.TestCase):
    def test_an_appliance_that_is_off_is_not_a_power_cut(self):
        ents = {"binary_sensor.lavatrice_potenza": {"name": "Lavatrice Potenza", "domain": "binary_sensor", "device_class": "power",
                                                    "device_id": "plug1", "entity_id": "binary_sensor.lavatrice_potenza"},
                "switch.lavatrice": {"name": "Lavatrice", "domain": "switch", "device_id": "plug1"}}
        states = {"binary_sensor.lavatrice_potenza": {"state": "off"}, "switch.lavatrice": {"state": "on"}}
        self.assertIsNone(run(source("power_outage"), ents, states))

    def test_a_supply_sensor_reports_the_cut(self):
        ents = {"binary_sensor.rete": {"name": "Rete elettrica", "domain": "binary_sensor", "device_class": "power"},
                "binary_sensor.sensore": {"name": "Sensore corrente", "domain": "binary_sensor", "device_class": "power", "device_id": "d"},
                "sensor.sensore_batteria": {"name": "Batteria", "domain": "sensor", "device_class": "battery", "device_id": "d"}}
        states = {"binary_sensor.rete": {"state": "off"}, "binary_sensor.sensore": {"state": "off"}, "sensor.sensore_batteria": {"state": "90"}}
        data = run(source("power_outage"), ents, states)
        self.assertEqual(sorted(r["name"] for r in data["items"]), ["Rete elettrica", "Sensore corrente"])


class PowerHighTest(unittest.TestCase):
    def test_available_contract_power_is_not_consumption(self):
        ents = {"sensor.potenza_contrattuale_disponibile": {"name": "Potenza contrattuale disponibile", "domain": "sensor", "device_class": "power",
                                                            "entity_id": "sensor.potenza_contrattuale_disponibile"},
                "sensor.limite": {"name": "Limite", "domain": "sensor", "device_class": "power", "category": "config"},
                "sensor.forno": {"name": "Forno", "domain": "sensor", "device_class": "power"}}
        w = {"unit_of_measurement": "W"}
        states = {"sensor.potenza_contrattuale_disponibile": {"state": "6600", "attrs": w}, "sensor.limite": {"state": "6000", "attrs": w},
                  "sensor.forno": {"state": "3200", "attrs": w}}
        data = run(source("power_high"), ents, states)
        self.assertEqual([r["name"] for r in data["items"]], ["Forno"])


class SeenSignatureTest(unittest.TestCase):
    def test_moving_figures_do_not_make_a_widget_new(self):
        a = {"level": "watch", "items": [{"id": "sensor.forno", "name": "Forno", "value": 3200.0, "since": 1.0, "critical": False}]}
        b = {"level": "watch", "items": [{"id": "sensor.forno", "name": "Forno", "value": 3310.5, "since": 9.0, "critical": False}]}
        c = {"level": "alert", "items": [{"id": "sensor.forno", "name": "Forno", "value": 4600.0, "since": 9.0, "critical": True}]}
        self.assertEqual(Desk._sig(a), Desk._sig(b))
        self.assertNotEqual(Desk._sig(a), Desk._sig(c))
        self.assertEqual(stable({"n": 3, "ok": True, "s": "x"}), {"ok": True, "s": "x"})

    def test_refreshing_widgets_already_seen_are_dropped_but_ambient_ones_stay(self):
        desk = Desk.__new__(Desk)
        desk.widgets = {"power_high": {"category": "home"}, "clock": {"category": "ambient"}}
        desk.novelty = mock.Mock(penalty=mock.Mock(return_value=0.0), exhausted=mock.Mock(return_value=True))
        items = [{"id": "power_high", "key": "power_high", "priority": 44, "shown_at": 1.0, "data": {}, "refresh": 120},
                 {"id": "clock", "key": "clock", "priority": 10, "shown_at": 1.0, "data": {}, "refresh": 1}]
        self.assertEqual([i["id"] for i in desk._rotate(items)], ["clock"])


class PressureTest(unittest.TestCase):
    ENTS = {"sensor.stu_rack_pressure": {"name": "STU Rack Pressione", "domain": "sensor", "device_class": "atmospheric_pressure"}}

    def judge(self, reading, elevation=None, weather=None):
        states = {"sensor.stu_rack_pressure": {"state": str(reading), "attrs": {"unit_of_measurement": "hPa"}}}
        if weather is not None:
            states["weather.casa"] = {"state": "sunny", "attrs": {"pressure": weather, "pressure_unit": "hPa"}}
        brain = SimpleNamespace(entities=self.ENTS, states=states, areas={}, area_entities={}, elevation=elevation)
        with mock.patch.object(home, "brain", brain):
            return source("pressure_drop")()

    def test_a_house_on_a_hill_is_not_bad_weather(self):
        self.assertIsNone(self.judge(998.1, elevation=230))
        self.assertIsNone(self.judge(998.1, weather=1026.1))

    def test_a_wrong_elevation_yields_to_the_weather_service(self):
        self.assertIsNone(self.judge(998.1, elevation=0, weather=1026.1))

    def test_a_real_low_is_reported_at_sea_level(self):
        data = self.judge(970.0, elevation=230)
        self.assertEqual(data["items"][0]["side"], "low")
        self.assertAlmostEqual(data["items"][0]["value"], 996.9, delta=0.3)

    def test_an_unknown_altitude_is_not_judged(self):
        self.assertIsNone(self.judge(998.1))


if __name__ == "__main__":
    unittest.main()
