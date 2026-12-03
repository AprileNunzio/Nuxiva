import importlib.util
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

from agenti.desktop import family
from agenti.home_assistant import home

AGENTI = Path(__file__).resolve().parents[1] / "agenti"


def brain(entities: dict, states: dict, areas: dict | None = None):
    areas = areas or {}
    return SimpleNamespace(entities=entities, states=states, areas={a: {"name": a.title()} for a in areas}, area_entities=areas)


def sensor(cls: str, name: str = "S", domain: str = "sensor", **extra) -> dict:
    return {"name": name, "domain": domain, "device_class": cls, **extra}


class RangeTest(unittest.TestCase):
    def source(self, **spec):
        return family.build({"kind": "range", "classes": ["pm25"], "unit": "µg/m³", **spec})

    def run_with(self, src, ents, states, areas=None):
        with mock.patch.object(home, "brain", brain(ents, states, areas)):
            return src()

    def test_units_are_normalised_and_unknown_units_are_ignored(self):
        src = self.source(units={"µg/m³": 1, "mg/m³": 1000}, high=35, crit_high=75)
        ents = {"sensor.a": sensor("pm25", "A"), "sensor.b": sensor("pm25", "B"), "sensor.c": sensor("pm25", "C")}
        states = {"sensor.a": {"state": "0.05", "attrs": {"unit_of_measurement": "mg/m³"}}, "sensor.b": {"state": "50", "attrs": {"unit_of_measurement": "ppm"}},
                  "sensor.c": {"state": "20", "attrs": {"unit_of_measurement": "µg/m³"}}}
        data = self.run_with(src, ents, states, {"salotto": ["sensor.a"]})
        self.assertEqual((data["level"], [(r["name"], r["value"], r["area"], r["critical"]) for r in data["items"]]), ("watch", [("A", 50.0, "Salotto", False)]))

    def test_critical_sorts_first_and_low_side_works(self):
        src = family.build({"kind": "range", "classes": ["atmospheric_pressure"], "unit": "hPa", "low": 1005, "crit_low": 985})
        ents = {"sensor.a": sensor("atmospheric_pressure", "A"), "sensor.b": sensor("atmospheric_pressure", "B"), "sensor.c": sensor("atmospheric_pressure", "C")}
        states = {"sensor.a": {"state": "1000"}, "sensor.b": {"state": "980"}, "sensor.c": {"state": "1013"}}
        data = self.run_with(src, ents, states)
        self.assertEqual((data["level"], [(r["name"], r["side"]) for r in data["items"]]), ("alert", [("B", "low"), ("A", "low")]))

    def test_fahrenheit_and_garbage_and_disabled(self):
        src = family.build({"kind": "range", "classes": ["temperature"], "unit": "°C", "high": 30})
        ents = {"sensor.a": sensor("temperature", "A"), "sensor.b": sensor("temperature", "B"), "sensor.c": sensor("temperature", "C", disabled=1), "sensor.d": sensor("temperature", "D")}
        states = {"sensor.a": {"state": "95", "attrs": {"unit_of_measurement": "°F"}}, "sensor.b": {"state": "nan"}, "sensor.c": {"state": "50"}, "sensor.d": {"state": "unavailable"}}
        data = self.run_with(src, ents, states)
        self.assertEqual([(r["name"], r["value"], r["unit"]) for r in data["items"]], [("A", 35.0, "°C")])
        self.assertIsNone(self.run_with(src, ents, {**states, "sensor.a": {"state": "60", "attrs": {"unit_of_measurement": "°F"}}}))

    def test_attribute_mode_and_row_limit(self):
        src = family.build({"kind": "range", "domain": "climate", "attr": "current_humidity", "unit": "%", "high": 70})
        ents = {f"climate.c{i}": {"name": f"C{i}", "domain": "climate"} for i in range(12)}
        states = {eid: {"state": "heat", "attrs": {"current_humidity": 80 + i}} for i, eid in enumerate(ents)}
        data = self.run_with(src, ents, states)
        self.assertEqual((len(data["items"]), data["more"]), (family.MAX_ROWS, 4))


class SwitchedTest(unittest.TestCase):
    def test_on_and_off_states_and_grace(self):
        src = family.build({"kind": "on", "classes": ["power"], "states": ["off"], "grace": 120, "critical": True})
        ents = {"binary_sensor.a": sensor("power", "A", "binary_sensor"), "binary_sensor.b": sensor("power", "B", "binary_sensor"), "binary_sensor.c": sensor("motion", "C", "binary_sensor")}
        states = {"binary_sensor.a": {"state": "off", "lc": 1.0}, "binary_sensor.b": {"state": "on"}, "binary_sensor.c": {"state": "off"}}
        with mock.patch.object(home, "brain", brain(ents, states)):
            data = src()
        self.assertEqual((data["level"], [r["name"] for r in data["items"]]), ("alert", ["A"]))
        with mock.patch.object(family.time, "time", return_value=60.0), mock.patch.object(home, "brain", brain(ents, states)):
            self.assertIsNone(src())

    def test_state_domain_with_critical_states(self):
        src = family.build({"kind": "state", "domain": "lawn_mower", "states": ["mowing", "error"], "critical_states": ["error"]})
        ents = {"lawn_mower.a": {"name": "A", "domain": "lawn_mower"}, "lawn_mower.b": {"name": "B", "domain": "lawn_mower"}}
        with mock.patch.object(home, "brain", brain(ents, {"lawn_mower.a": {"state": "mowing"}, "lawn_mower.b": {"state": "docked"}})):
            self.assertEqual(src()["level"], "watch")
        with mock.patch.object(home, "brain", brain(ents, {"lawn_mower.a": {"state": "mowing"}, "lawn_mower.b": {"state": "error"}})):
            data = src()
        self.assertEqual((data["level"], data["items"][0]["name"]), ("alert", "B"))

    def test_unknown_kind_is_rejected(self):
        with self.assertRaises(ValueError):
            family.build({"kind": "other"})


class EveryFamilyWidgetTest(unittest.TestCase):
    def test_each_generated_source_loads_and_stays_quiet_on_an_empty_home(self):
        sources = sorted(AGENTI.glob("*/*/widget/*/source.py"))
        loaded = 0
        for path in sources:
            if "agenti.desktop.family" not in path.read_text(encoding="utf-8"):
                continue
            spec = importlib.util.spec_from_file_location(f"family_{path.parent.name}", path)
            module = importlib.util.module_from_spec(spec)
            spec.loader.exec_module(module)
            with self.subTest(widget=path.parent.name), mock.patch.object(home, "brain", brain({}, {})):
                self.assertIsNone(module.source())
            loaded += 1
        self.assertGreater(loaded, 0)
