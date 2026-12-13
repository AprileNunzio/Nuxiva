import importlib.util
import sys
import types
import unittest
from pathlib import Path
from unittest import mock

SOURCE = Path(__file__).resolve().parents[1] / "agenti/domotica/devices/widget/appliance_3d/source.py"


def washer(entities: dict, states: dict):
    spec = importlib.util.spec_from_file_location("washer_source", SOURCE)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    brain = types.SimpleNamespace(entities=entities, states=states)
    fake = types.SimpleNamespace(home=types.SimpleNamespace(brain=brain))
    with mock.patch.dict(sys.modules, {"agenti.home_assistant": fake}):
        return module.source()


class ApplianceSourceTest(unittest.TestCase):
    def test_a_smart_plug_connection_is_not_a_running_washer(self):
        eid = "binary_sensor.presa_lavatrice_cloud_connection"
        self.assertIsNone(washer({eid: {"name": "Presa Lavatrice Cloud connection"}},
                                 {eid: {"state": "on", "attrs": {"device_class": "connectivity"}}}))

    def test_a_powered_plug_alone_is_not_a_cycle(self):
        eid = "sensor.lavatrice_presa"
        self.assertIsNone(washer({eid: {"name": "Lavatrice"}}, {eid: {"state": "on"}}))

    def test_a_real_cycle_is_reported(self):
        eid = "sensor.lavatrice"
        found = washer({eid: {"name": "Lavatrice"}}, {eid: {"state": "spin", "attrs": {"remaining_time": 7}}})
        self.assertEqual((found["state"], found["remaining_min"]), ("spin", 7))


if __name__ == "__main__":
    unittest.main()
