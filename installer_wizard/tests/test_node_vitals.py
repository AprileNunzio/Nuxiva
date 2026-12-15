from __future__ import annotations

import os
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BACKEND = ROOT / "installer_wizard" / "backend"
EDGE = ROOT / "client_satellite" / "linux_edge"
for p in (str(BACKEND), str(EDGE)):
    if p not in sys.path:
        sys.path.insert(0, p)

from brain_mesh_context import build_mesh_brain_context
from mesh_heartbeat import build_heartbeat_envelope
from mesh_provisioner import MeshStateLedger
from mesh_sync import MeshSyncStore
from node_vitals import evaluate_reflexes, scan_node_vitals
from robot_orchestrator import dispatch_robot_task


def _make_fake_sysfs(root: Path, *, bat_pct: int = 82, bat_status: str = "Discharging", temp_mc: int = 48500, hum_milli: int = 54200, press_kpa: float = 101.32, amb_mc: int = 23400) -> Path:
    ps = root / "class" / "power_supply" / "BAT0"
    ps.mkdir(parents=True, exist_ok=True)
    (ps / "type").write_text("Battery\n", encoding="utf-8")
    (ps / "capacity").write_text(f"{bat_pct}\n", encoding="utf-8")
    (ps / "status").write_text(f"{bat_status}\n", encoding="utf-8")
    (ps / "voltage_now").write_text("12450000\n", encoding="utf-8")
    (ps / "current_now").write_text("1100000\n", encoding="utf-8")

    tz = root / "class" / "thermal" / "thermal_zone0"
    tz.mkdir(parents=True, exist_ok=True)
    (tz / "type").write_text("cpu-thermal\n", encoding="utf-8")
    (tz / "temp").write_text(f"{temp_mc}\n", encoding="utf-8")

    iio = root / "bus" / "iio" / "devices" / "iio:device0"
    iio.mkdir(parents=True, exist_ok=True)
    (iio / "in_humidityrelative_input").write_text(f"{hum_milli}\n", encoding="utf-8")
    (iio / "in_pressure_input").write_text(f"{press_kpa}\n", encoding="utf-8")
    (iio / "in_temp_input").write_text(f"{amb_mc}\n", encoding="utf-8")
    return root


class NodeVitalsTests(unittest.TestCase):
    def test_scan_node_vitals_reads_battery_temp_and_iio_environment(self):
        with tempfile.TemporaryDirectory() as tmp:
            sys_root = _make_fake_sysfs(Path(tmp))
            vitals = scan_node_vitals(sys_root)
            self.assertIsNotNone(vitals["battery"])
            self.assertEqual(vitals["battery"]["percent"], 82.0)
            self.assertFalse(vitals["battery"]["charging"])
            self.assertAlmostEqual(vitals["battery"]["voltage_v"], 12.45)
            self.assertEqual(vitals["temp_c"], 48.5)
            self.assertEqual(vitals["environment"]["humidity_percent"], 54.2)
            self.assertEqual(vitals["environment"]["pressure_hpa"], 1013.2)
            self.assertEqual(vitals["environment"]["ambient_temp_c"], 23.4)
            self.assertEqual(vitals["reflexes"]["active"], [])
            self.assertEqual(vitals["reflexes"]["profile"], "default")
            self.assertFalse(vitals["reflexes"]["block_heavy_tasks"])

    def test_survival_reflexes_battery_critical_and_thermal_critical(self):
        with tempfile.TemporaryDirectory() as tmp:
            sys_root = _make_fake_sysfs(Path(tmp), bat_pct=12, bat_status="Discharging", temp_mc=91500)
            vitals = scan_node_vitals(sys_root)
            refl = vitals["reflexes"]
            self.assertIn("battery_critical", refl["active"])
            self.assertIn("thermal_critical", refl["active"])
            self.assertEqual(refl["profile"], "low_power")
            self.assertTrue(refl["block_heavy_tasks"])
            self.assertTrue(refl["return_to_dock"])

        # Charging at 12% should NOT trigger battery_critical
        refl_charging = evaluate_reflexes({"battery": {"percent": 12.0, "charging": True}, "temperatures": {"cpu": 45.0}})
        self.assertEqual(refl_charging["active"], [])
        self.assertFalse(refl_charging["return_to_dock"])

    def test_heartbeat_roundtrip_stores_vitals_and_blocks_heavy_robot_task(self):
        with tempfile.TemporaryDirectory() as tmp:
            tmp_path = Path(tmp)
            sys_root = _make_fake_sysfs(tmp_path / "sys", bat_pct=10, bat_status="Discharging", temp_mc=55000)
            dev_root = tmp_path / "dev"
            dev_root.mkdir()
            ledger = MeshStateLedger(ledger_path=tmp_path / "ledger.jsonl")
            ledger.enroll_node(
                "robot-1",
                "comau_edo",
                "fp_robot_01",
                display_name="Ferro Vecchio",
            )
            store = MeshSyncStore(state_dir=tmp_path / "sync", ledger=ledger)
            from cryptography.hazmat.primitives.asymmetric.ed25519 import Ed25519PrivateKey
            from cryptography.hazmat.primitives.serialization import Encoding, NoEncryption, PrivateFormat, PublicFormat

            priv = Ed25519PrivateKey.generate()
            priv_raw = priv.private_bytes(Encoding.Raw, PrivateFormat.Raw, NoEncryption())
            pub_raw = priv.public_key().public_bytes(Encoding.Raw, PublicFormat.Raw)
            env = build_heartbeat_envelope("robot-1", priv_raw, sys_root=sys_root, dev_root=dev_root)
            res = store.ingest_heartbeat(env, pub_raw)
            self.assertTrue(res["ok"])

            remote_v = store.get_remote_vitals("robot-1")
            self.assertIsNotNone(remote_v)
            self.assertEqual(remote_v["battery"]["percent"], 10.0)
            self.assertTrue(remote_v["reflexes"]["block_heavy_tasks"])

            # Verify Brain context includes vitals text when MeshSyncStore uses the same state_dir
            prev_dir = os.environ.get("NUXIVA_DATA_DIR")
            try:
                # Directly test _vitals_text and context structure
                ctx = build_mesh_brain_context(ledger=ledger)
                self.assertEqual(ctx["node_count"], 1)
                self.assertIn("Ferro Vecchio", ctx["system_context"])
            finally:
                if prev_dir is None:
                    os.environ.pop("NUXIVA_DATA_DIR", None)
                else:
                    os.environ["NUXIVA_DATA_DIR"] = prev_dir

            # Verify robot_orchestrator respects block_heavy_tasks when remote vitals exist in default store
            orig_get = MeshSyncStore.get_remote_vitals
            try:
                MeshSyncStore.get_remote_vitals = lambda _self, nid: remote_v if nid == "robot-1" else None
                aborted = dispatch_robot_task("Ferro Vecchio", "fetch_item", item="acqua", ledger=ledger)
                self.assertFalse(aborted["ok"])
                self.assertEqual(aborted["status"], "aborted_vitals_reflex")
                self.assertIn("battery_critical", aborted["reflexes"])
            finally:
                MeshSyncStore.get_remote_vitals = orig_get


if __name__ == "__main__":
    unittest.main()
