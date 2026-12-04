import asyncio
import json
import unittest
from unittest import mock

import eng_service
from agenti.cablaggio.tools import cablaggio_tools
from agenti.elettronica.tools import elettronica_tools
from agenti.firmware.tools import firmware_tools
from agenti.ergonomia.tools import ergonomia_tools
from agenti.idraulica.tools import idraulica_tools
from agenti.chimica.tools import chimica_tools
from agenti.controllo.tools import controllo_tools
from agenti.iot.tools import iot_tools
from agenti.logistica.tools import logistica_tools
from agenti.pcb.tools import pcb_tools
from agenti.strutture.tools import strutture_tools
from agenti.energia.tools import energia_tools
from agenti.pianificazione.tools import pianificazione_tools
from agenti.sourcing.tools import sourcing_tools
from agenti.termotecnica.tools import termotecnica_tools
from agenti.materiali.tools import materiali_tools
from agenti.saldature.tools import saldature_tools
from agenti.robotica.tools import robotica_tools

REPORT = {"kind": "wire", "verdict": "pass", "provenance": "calculated", "checks": [], "assumptions": [], "review_required": True}


def run(coro):
    return asyncio.run(coro)


class ServiceTest(unittest.TestCase):
    def test_request_is_forwarded_compact_only_for_allowed_kinds(self):
        engine = mock.Mock(return_value=json.dumps(REPORT))
        with mock.patch("native_module.feature", return_value=engine):
            self.assertEqual(eng_service.check({"kind": "wire", "awg": 18}, frozenset({"wire"})), REPORT)
            sent = engine.call_args.args[0]
            self.assertEqual(json.loads(sent), {"kind": "wire", "awg": 18})
            with self.assertRaises(ValueError):
                eng_service.check({"kind": "thermal"}, frozenset({"wire"}))
            self.assertEqual(engine.call_count, 1)

    def test_bad_requests_and_missing_engine_fail_loudly(self):
        with mock.patch("native_module.feature", return_value=None):
            with self.assertRaises(RuntimeError):
                eng_service.check({"kind": "wire"}, frozenset({"wire"}))
        with mock.patch("native_module.feature", return_value=mock.Mock()):
            for bad in ("{", "[]", "x" * (eng_service.MAX_REQUEST + 1)):
                with self.assertRaises(ValueError):
                    eng_service.check(bad, frozenset({"wire"}))


class ToolsTest(unittest.TestCase):
    def test_each_agent_tool_only_accepts_its_own_kinds(self):
        engine = mock.Mock(return_value=json.dumps(REPORT))
        cases = [(cablaggio_tools.wire_check, "wire", "thermal"), (cablaggio_tools.harness_check, "harness", "wire"), (elettronica_tools.elec_power_check, "power_budget", "wire"),
                 (elettronica_tools.thermal_check, "thermal", "power_budget"), (idraulica_tools.fluid_check, "hydraulic_pump", "wire"),
                 (firmware_tools.mcu_check, "mcu_gpio", "hydraulic_pump"),
                 (robotica_tools.joint_check, "joint_drive", "wire"), (materiali_tools.structure_check, "beam", "wire"), (controllo_tools.control_check, "pid_loop", "beam"),
                 (controllo_tools.control_check, "sensor_chain", "wire"), (saldature_tools.weld_check, "weld_fillet", "beam"),
                 (pianificazione_tools.schedule_check, "critical_path", "beam"), (energia_tools.energy_check, "pv_system", "wire"),
                 (termotecnica_tools.hvac_check, "heat_load", "pv_system"), (sourcing_tools.cost_check, "cost_rollup", "beam"),
                 (strutture_tools.civil_check, "column_buckling", "beam"), (strutture_tools.civil_check, "footing", "wire"),
                 (logistica_tools.pack_check, "pallet_load", "beam"), (chimica_tools.chem_check, "dilution", "beam"),
                 (pcb_tools.pcb_check, "trace_width", "wire"), (pcb_tools.pcb_check, "microstrip", "wire"),
                 (iot_tools.link_check, "link_budget", "wire"), (elettronica_tools.circuit_check, "divider", "wire"),
                 (materiali_tools.structure_check, "bolt_joint", "thermal"), (ergonomia_tools.body_check, "body_load", "joint_drive")]
        with mock.patch("native_module.feature", return_value=engine):
            for tool, good, bad in cases:
                self.assertEqual(json.loads(run(tool(json.dumps({"kind": good})))), REPORT)
                self.assertEqual(run(tool(json.dumps({"kind": bad}))), "ERRORE eng_bad_kind")

    def test_engine_errors_are_reported_not_hidden(self):
        engine = mock.Mock(side_effect=ValueError("eng_bad_current_a"))
        with mock.patch("native_module.feature", return_value=engine):
            self.assertEqual(run(cablaggio_tools.wire_check(json.dumps({"kind": "wire"}))), "ERRORE eng_bad_current_a")
        with mock.patch("native_module.feature", return_value=None):
            self.assertEqual(run(cablaggio_tools.wire_check(json.dumps({"kind": "wire"}))), "ERRORE eng_native_missing")


if __name__ == "__main__":
    unittest.main()
