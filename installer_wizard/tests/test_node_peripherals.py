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

import mesh_provisioner  # noqa: E402
import node_peripherals  # noqa: E402


class TestNodePeripherals(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.base = Path(self.tmp.name)
        self.sys_root = self.base / "sys"
        self.dev_root = self.base / "dev"
        self.sys_root.mkdir()
        self.dev_root.mkdir()
        self.ledger_path = self.base / "mesh_state_ledger.jsonl"
        self._old_ledger = os.environ.get("NUXIVA_MESH_LEDGER_FILE")
        os.environ["NUXIVA_MESH_LEDGER_FILE"] = str(self.ledger_path)
        self.ledger = mesh_provisioner.MeshStateLedger(ledger_path=self.ledger_path)

    def tearDown(self):
        if self._old_ledger is None:
            os.environ.pop("NUXIVA_MESH_LEDGER_FILE", None)
        else:
            os.environ["NUXIVA_MESH_LEDGER_FILE"] = self._old_ledger

    def test_headless_node_hides_absent_hardware_modules(self):
        # Disconnected HDMI connector -> display must NOT be shown
        drm = self.sys_root / "class" / "drm" / "card0-HDMI-A-1"
        drm.mkdir(parents=True)
        (drm / "status").write_text("disconnected\n", encoding="utf-8")

        res = node_peripherals.scan_node_peripherals(
            "nuxiva-server",
            sys_root=self.sys_root,
            dev_root=self.dev_root,
            ledger=self.ledger,
        )
        self.assertFalse(res["capabilities"]["has_display"])
        self.assertNotIn("display", res["present_modules"])
        self.assertNotIn("whiteboard", res["present_modules"])
        self.assertNotIn("bluetooth", res["present_modules"])
        self.assertNotIn("camera", res["present_modules"])
        self.assertIn("connections", res["present_modules"])
        self.assertIn("task_manager", res["present_modules"])

    def test_auto_detects_usb_zigbee_and_bluetooth_and_persists_config(self):
        usb_zig = self.sys_root / "bus" / "usb" / "devices" / "1-1"
        usb_zig.mkdir(parents=True)
        (usb_zig / "idVendor").write_text("10c4\n", encoding="utf-8")
        (usb_zig / "idProduct").write_text("ea60\n", encoding="utf-8")
        (usb_zig / "product").write_text("Sonoff Zigbee 3.0 USB Dongle Plus\n", encoding="utf-8")

        usb_bt = self.sys_root / "bus" / "usb" / "devices" / "1-2"
        usb_bt.mkdir(parents=True)
        (usb_bt / "idVendor").write_text("0a12\n", encoding="utf-8")
        (usb_bt / "idProduct").write_text("0001\n", encoding="utf-8")
        (usb_bt / "bDeviceClass").write_text("e0\n", encoding="utf-8")
        (usb_bt / "product").write_text("CSR8510 Bluetooth USB Dongle\n", encoding="utf-8")

        res = node_peripherals.scan_node_peripherals(
            "raspi-cucina",
            sys_root=self.sys_root,
            dev_root=self.dev_root,
            ledger=self.ledger,
        )
        self.assertTrue(res["capabilities"]["has_zigbee"])
        self.assertTrue(res["capabilities"]["has_bluetooth"])
        self.assertIn("bluetooth", res["present_modules"])

        zig = next(p for p in res["peripherals"] if p["kind"] == "usb_zigbee")
        node_peripherals.save_peripheral_config(
            "raspi-cucina",
            zig["id"],
            "usb_zigbee",
            {"channel": 20, "permit_join": True},
            ledger=self.ledger,
        )

        res2 = node_peripherals.scan_node_peripherals(
            "raspi-cucina",
            sys_root=self.sys_root,
            dev_root=self.dev_root,
            ledger=self.ledger,
        )
        zig2 = next(p for p in res2["peripherals"] if p["kind"] == "usb_zigbee")
        self.assertEqual(zig2["config"]["channel"], 20)
        self.assertTrue(zig2["config"]["permit_join"])
        self.assertTrue(self.ledger.verify_chain()["valid"])


if __name__ == "__main__":
    unittest.main()
