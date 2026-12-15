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


class TestMeshProvisionerAndLedger(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.ledger_path = Path(self.tmp.name) / "mesh_state_ledger.jsonl"
        self._old = os.environ.get("NUXIVA_MESH_LEDGER_FILE")
        os.environ["NUXIVA_MESH_LEDGER_FILE"] = str(self.ledger_path)
        self.ledger = mesh_provisioner.MeshStateLedger(ledger_path=self.ledger_path)

    def tearDown(self):
        if self._old is None:
            os.environ.pop("NUXIVA_MESH_LEDGER_FILE", None)
        else:
            os.environ["NUXIVA_MESH_LEDGER_FILE"] = self._old

    def test_all_device_tier_plans_valid_and_ordered(self):
        plans = mesh_provisioner.list_device_plans()
        ids = {p["embodiment_id"] for p in plans}
        self.assertTrue(
            {"esp32_voice", "tv_android", "smart_hub", "raspberry_edge", "smartphone", "robot_template", "pc_brain", "pc_linux"}.issubset(ids)
        )
        esp = mesh_provisioner.plan_installation("esp32_voice")
        self.assertEqual(esp["tier"], 0)
        self.assertIn("senses.hearing.wakeword", esp["install_modules"])
        self.assertIn("mind.reasoning", esp["offload_to_mesh"])

        robot = mesh_provisioner.plan_installation("robot_template")
        self.assertEqual(robot["tier"], 3)
        self.assertTrue(robot["estop_required"])
        self.assertIn("actuators.bounded", robot["scopes"])

    def test_blocks_tier_scope_escalation(self):
        with self.assertRaises(mesh_provisioner.ScopeEscalationError):
            mesh_provisioner.validate_tier_scopes(0, ["audio.capture", "actuators.bounded"])
        with self.assertRaises(mesh_provisioner.ScopeEscalationError):
            mesh_provisioner.validate_tier_scopes(1, ["*"])

    def test_hash_chained_8080_ledger_enroll_revoke_and_tamper_detection(self):
        self.ledger.append_state_change("algorithms", "SELECT_ALGORITHM", {"slot": "senses.vision.gesture", "algorithm_id": "nuxiva_hand_intelligence"})
        self.ledger.append_state_change("updater", "SET_POLICY", {"branch": "beta"})
        self.ledger.enroll_node("esp32_kitchen", "esp32_voice", "fp_abc123")
        self.ledger.enroll_node("phone_nunzio", "smartphone", "fp_def456")
        self.ledger.revoke_node("phone_nunzio", "lost_device")

        status = self.ledger.status()
        self.assertTrue(status["valid"])
        self.assertEqual(status["length"], 5)
        nodes = {n["node_id"]: n for n in status["nodes"]}
        self.assertFalse(nodes["esp32_kitchen"]["revoked"])
        self.assertTrue(nodes["phone_nunzio"]["revoked"])

        # Tamper with the ledger file on disk -> verify_chain MUST fail
        raw = self.ledger_path.read_text(encoding="utf-8")
        self.ledger_path.write_text(raw.replace("beta", "hacked"), encoding="utf-8")
        with self.assertRaises(mesh_provisioner.LedgerIntegrityError):
            self.ledger.verify_chain()


if __name__ == "__main__":
    unittest.main()
