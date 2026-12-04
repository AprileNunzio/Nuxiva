import asyncio
import json
import unittest
from unittest import mock

from agenti.meccanica import service
from agenti.meccanica.tools import meccanica_tools

REPORT = {"kind": "beam", "verdict": "pass", "provenance": "calculated", "checks": [], "assumptions": [], "review_required": True}
REQUEST = {"kind": "beam", "material": "steel_s235", "support": "cantilever", "length_mm": 500,
           "section": {"shape": "rectangle", "width_mm": 20, "height_mm": 40}, "load": {"type": "point", "value_n": 1000}}


class MechServiceTest(unittest.TestCase):
    def test_request_reaches_the_native_engine_as_compact_json(self):
        engine = mock.Mock(return_value=json.dumps(REPORT))
        with mock.patch("native_module.feature", return_value=engine):
            self.assertEqual(service.check(REQUEST), REPORT)
        sent = engine.call_args.args[0]
        self.assertEqual(json.loads(sent), REQUEST)
        self.assertNotIn(" ", sent.replace('"load"', ""))

    def test_missing_engine_and_oversized_requests_fail_loudly(self):
        with mock.patch("native_module.feature", return_value=None):
            with self.assertRaises(RuntimeError):
                service.check(REQUEST)
        with mock.patch("native_module.feature", return_value=mock.Mock()):
            with self.assertRaises(ValueError):
                service.check("x" * (service.MAX_REQUEST + 1))


class MechToolTest(unittest.TestCase):
    def run_tool(self, request):
        return asyncio.run(meccanica_tools.mech_check(request))

    def test_tool_returns_the_report_as_json(self):
        with mock.patch.object(service, "check", return_value=REPORT):
            self.assertEqual(json.loads(self.run_tool(json.dumps(REQUEST))), REPORT)

    def test_engine_errors_are_reported_not_hidden(self):
        with mock.patch.object(service, "check", side_effect=ValueError("mech_bad_length_mm")):
            self.assertEqual(self.run_tool("{}"), "ERRORE mech_bad_length_mm")
        with mock.patch.object(service, "check", side_effect=RuntimeError("mech_native_missing")):
            self.assertEqual(self.run_tool("{}"), "ERRORE mech_native_missing")


if __name__ == "__main__":
    unittest.main()
