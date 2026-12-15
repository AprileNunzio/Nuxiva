from __future__ import annotations

import sys
import tempfile
import time
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BACKEND = ROOT / "installer_wizard" / "backend"
EDGE = ROOT / "client_satellite" / "linux_edge"
for p in (str(BACKEND), str(EDGE)):
    if p not in sys.path:
        sys.path.insert(0, p)

from comau_edo_driver import ComauEdoDriver  # noqa: E402
from embodiment_safety import SafetyViolation  # noqa: E402
from mesh_heartbeat import sync_once  # noqa: E402
from mesh_provisioner import MeshStateLedger  # noqa: E402
from mesh_sync import MeshSyncError, MeshSyncStore, sign_envelope, verify_envelope  # noqa: E402
from peripheral_runtime import PeripheralRuntimeError, apply_peripheral_runtime  # noqa: E402


class TestLiveBridgesAndSync(unittest.TestCase):
    def test_signed_heartbeat_sync_and_remote_config_roundtrip(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            ledger = MeshStateLedger(base / "ledger.jsonl")
            store = MeshSyncStore(state_dir=base / "sync", ledger=ledger)
            secret = b"nuxiva-test-mesh-hmac-secret-key-0123456789"

            # 1. Queue a Zigbee config on the Brain for remote node "ferro-vecchio"
            store.enqueue_remote_config(
                "ferro-vecchio",
                "usb-zigbee-1",
                "zigbee",
                {"serial_port": "/dev/ttyUSB0", "channel": 20, "pan_id": "0x2b3c", "permit_join": True},
                operator="admin",
            )

            # 2. Edge node runs sync_once -> Brain verifies signature, stores snapshot, returns pending config
            def fake_sender(_url: str, body: dict, _headers: dict) -> dict:
                return store.ingest_heartbeat(body["envelope"], bytes.fromhex(body["verify_key_hex"]))

            res = sync_once(
                "http://brain.local:8080",
                "ferro-vecchio",
                secret,
                secret.hex(),
                sender=fake_sender,
                state_dir=base / "edge_runtime",
                dry_run=True,
            )
            self.assertTrue(res["ok"])
            self.assertEqual(len(res["applied_configs"]), 1)
            self.assertEqual(res["applied_configs"][0]["bridge"], "zigbee")
            self.assertEqual(res["applied_configs"][0]["channel"], 20)
            self.assertTrue(Path(res["applied_configs"][0]["config_path"]).exists())

            snap = store.get_remote_peripherals("ferro-vecchio")
            self.assertIsNotNone(snap)
            self.assertTrue(snap["remote"])

    def test_verify_envelope_rejects_expired_and_tampered(self) -> None:
        secret = b"nuxiva-anti-replay-secret"
        old_env = sign_envelope({"node_id": "n1", "ts": int(time.time()) - 300}, secret)
        with self.assertRaises(MeshSyncError):
            verify_envelope(old_env, secret)
        good_env = sign_envelope({"node_id": "n1"}, secret)
        good_env["payload"]["node_id"] = "evil"
        with self.assertRaises(MeshSyncError):
            verify_envelope(good_env, secret)

    def test_peripheral_runtime_validation(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            bt = apply_peripheral_runtime(
                "bt-0",
                "bluetooth",
                {"adapter": "hci0", "alias": "Ferro Vecchio", "discoverable": True},
                state_dir=base,
                dry_run=True,
            )
            self.assertTrue(bt["applied"])
            self.assertTrue(Path(bt["config_path"]).exists())
            with self.assertRaises(PeripheralRuntimeError):
                apply_peripheral_runtime("z1", "zigbee", {"channel": 99}, state_dir=base)
            with self.assertRaises(PeripheralRuntimeError):
                apply_peripheral_runtime("bt-bad", "bluetooth", {"adapter": "hci0; rm -rf /"}, state_dir=base, dry_run=True)

    def test_comau_edo_driver_urdf_limits_and_estop(self) -> None:
        sent = []
        drv = ComauEdoDriver(
            host="127.0.0.1",
            transport=lambda frame: (sent.append(frame) or {"ok": True}),
        )
        drv.guard.reset_estop("test")
        try:
            out = drv.move_joints({"j1": 0.5, "j2": -0.3}, speed_pct=20)
            self.assertTrue(out["ok"])
            self.assertEqual(len(sent), 1)
            grip = drv.set_gripper(40.0)
            self.assertTrue(grip["ok"])
            with self.assertRaises(SafetyViolation):
                drv.move_joints({"j1": 99.0}, speed_pct=20)
            drv.emergency_stop("test_estop")
            with self.assertRaises(SafetyViolation):
                drv.move_joints({"j1": 0.0}, speed_pct=10)
        finally:
            drv.guard.reset_estop("test_cleanup")


if __name__ == "__main__":
    unittest.main()
