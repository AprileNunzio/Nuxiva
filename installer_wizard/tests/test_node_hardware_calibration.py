import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WIZARD = ROOT / "installer_wizard"
BACKEND = WIZARD / "backend"
for p in (str(ROOT), str(WIZARD), str(BACKEND)):
    if p not in sys.path:
        sys.path.insert(0, p)

import brain_mesh_context  # noqa: E402
import embodiment_safety  # noqa: E402
import mesh_provisioner  # noqa: E402
import node_calibration  # noqa: E402
import node_hardware  # noqa: E402


class TestNodeHardwareCalibrationAndBrainContext(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.ledger_path = Path(self.tmp.name) / "mesh_state_ledger.jsonl"
        self.estop_path = Path(self.tmp.name) / "estop.json"
        self._old_ledger = os.environ.get("NUXIVA_MESH_LEDGER_FILE")
        self._old_estop = os.environ.get("NUXIVA_ESTOP_FILE")
        os.environ["NUXIVA_MESH_LEDGER_FILE"] = str(self.ledger_path)
        os.environ["NUXIVA_ESTOP_FILE"] = str(self.estop_path)
        self.ledger = mesh_provisioner.MeshStateLedger(ledger_path=self.ledger_path)

    def tearDown(self):
        if self._old_ledger is None:
            os.environ.pop("NUXIVA_MESH_LEDGER_FILE", None)
        else:
            os.environ["NUXIVA_MESH_LEDGER_FILE"] = self._old_ledger
        if self._old_estop is None:
            os.environ.pop("NUXIVA_ESTOP_FILE", None)
        else:
            os.environ["NUXIVA_ESTOP_FILE"] = self._old_estop

    def test_configure_ferro_vecchio_autocalibrate_and_compile_brain_context(self):
        self.ledger.enroll_node("ferro-vecchio", "comau_edo", "fp_edo", display_name="Ferro Vecchio", room="cucina")
        self.ledger.enroll_node("esp32-cucina", "esp32_voice", "fp_esp", display_name="ESP32 Cucina", room="cucina")

        node_hardware.save_node_hardware(
            "ferro-vecchio",
            {
                "display_name": "Ferro Vecchio",
                "aliases": ["il braccio", "edo"],
                "room": "cucina",
                "embodiment_id": "comau_edo",
                "role_prompt": "Tu sei il nodo chiamato Ferro Vecchio e sei collegato tramite ethernet a e.DO",
                "nearby_objects": ["frigo"],
                "board": "raspberry_pi",
                "links": [
                    {"interface": "eth0", "protocol": "rosbridge_ws", "target": "ws://192.168.12.1:9090", "ip_cidr": "192.168.12.2/24", "label": "Comau e.DO"},
                    {"interface": "video0", "protocol": "usb_camera", "target": "/dev/video0", "label": "Webcam USB"},
                ],
            },
            ledger=self.ledger,
        )

        node_hardware.save_node_hardware(
            "esp32-cucina",
            {
                "display_name": "ESP32 Cucina",
                "room": "cucina",
                "embodiment_id": "esp32_voice",
                "board": "esp32",
                "pinout": [
                    {"pin": 14, "bus": "i2s", "role": "mic_sck", "label": "Microfono INMP441"},
                    {"pin": 4, "bus": "gpio_out", "role": "relay", "label": "Luce pensile"},
                    {"pin": 12, "bus": "gpio_in_pullup", "role": "estop_nc", "label": "Pulsante E-Stop"},
                ],
            },
            ledger=self.ledger,
        )

        cal_he = node_calibration.run_node_calibration("ferro-vecchio", "hand_eye", ledger=self.ledger)
        self.assertTrue(cal_he["calibration"]["passed"])
        cal_j = node_calibration.run_node_calibration("ferro-vecchio", "joints_homing", ledger=self.ledger)
        self.assertTrue(cal_j["calibration"]["passed"])
        self.assertEqual(cal_j["calibration"]["joints_verified"], 7)
        cal_a = node_calibration.run_node_calibration("esp32-cucina", "audio_env", ledger=self.ledger)
        self.assertTrue(cal_a["calibration"]["passed"])

        ctx = brain_mesh_context.build_mesh_brain_context(ledger=self.ledger)
        self.assertTrue(ctx["ledger_valid"])
        self.assertEqual(ctx["node_count"], 2)
        self.assertIn("Ferro Vecchio", ctx["system_context"])
        self.assertIn("collegato tramite ethernet a e.DO", ctx["system_context"])

        robot_tool = next(t for t in ctx["tools"] if t["name"] == "dispatch_robot_task")
        self.assertEqual(robot_tool["node_id"], "ferro-vecchio")
        self.assertTrue(robot_tool["calibrated"])

        pin_tool = next(t for t in ctx["tools"] if t["name"] == "set_node_pin")
        self.assertEqual([p["pin"] for p in pin_tool["pins"]], [4])  # E-Stop pin 12 is protected!

    def test_blocks_unsafe_esp32_pins_and_homing_under_estop(self):
        # Reserved SPI flash pin GPIO 6 must be rejected
        with self.assertRaises(node_hardware.HardwareConfigError):
            node_hardware.validate_pinout("esp32", [{"pin": 6, "bus": "gpio_out", "role": "relay"}])

        # Input-only GPIO 34 cannot be configured as output
        with self.assertRaises(node_hardware.HardwareConfigError):
            node_hardware.validate_pinout("esp32", [{"pin": 34, "bus": "gpio_out", "role": "relay"}])

        # Homing calibration MUST be blocked when E-Stop is engaged
        guard = embodiment_safety.SafetyGuard(embodiment_id="comau_edo")
        guard.trigger_estop("safety_test", operator="admin")
        with self.assertRaises(embodiment_safety.SafetyViolation):
            node_calibration.run_node_calibration("ferro-vecchio", "joints_homing", params={"embodiment_id": "comau_edo"}, ledger=self.ledger)
        guard.reset_estop(operator="admin")


if __name__ == "__main__":
    unittest.main()
