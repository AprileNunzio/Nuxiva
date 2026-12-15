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

import embodiment_safety  # noqa: E402
import mesh_provisioner  # noqa: E402
import robot_orchestrator  # noqa: E402


class TestFerroVecchioOrchestrator(unittest.TestCase):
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

        self.ledger.enroll_node(
            "ferro-vecchio",
            "comau_edo",
            "fp_edo_01",
            display_name="Ferro Vecchio",
            aliases=["il braccio", "edo"],
            room="cucina",
            nearby_objects=["frigo"],
        )
        self.ledger.enroll_node(
            "esp32-salotto",
            "esp32_voice",
            "fp_esp_01",
            display_name="Satellite Salotto",
            room="salotto",
        )

    def tearDown(self):
        if self._old_ledger is None:
            os.environ.pop("NUXIVA_MESH_LEDGER_FILE", None)
        else:
            os.environ["NUXIVA_MESH_LEDGER_FILE"] = self._old_ledger
        if self._old_estop is None:
            os.environ.pop("NUXIVA_ESTOP_FILE", None)
        else:
            os.environ["NUXIVA_ESTOP_FILE"] = self._old_estop

    def test_ferro_vecchio_fetches_beer_from_fridge_end_to_end(self):
        resolved = self.ledger.resolve_node("Ferro Vecchio", required_scope="actuators.bounded")
        self.assertIsNotNone(resolved)
        self.assertEqual(resolved["node_id"], "ferro-vecchio")
        self.assertEqual(self.ledger.resolve_node("il braccio")["node_id"], "ferro-vecchio")

        res = robot_orchestrator.dispatch_robot_task(
            "Ferro Vecchio",
            "fetch_item",
            item="birra",
            source="frigo",
            vision_observations={"workspace_clear": True, "detected_items": ["birra", "acqua"]},
            ledger=self.ledger,
        )
        self.assertTrue(res["ok"])
        self.assertEqual(res["status"], "completed")
        self.assertEqual(res["embodiment_id"], "comau_edo")
        phases = [s["phase"] for s in res["steps"]]
        self.assertEqual(phases, ["verify_workspace_clear", "open_source", "grasp_item", "deliver_item", "close_source"])
        self.assertTrue(self.ledger.verify_chain()["valid"])

    def test_item_missing_closes_fridge_safely(self):
        res = robot_orchestrator.dispatch_robot_task(
            "Ferro Vecchio",
            "fetch_item",
            item="birra",
            source="frigo",
            vision_observations={"workspace_clear": True, "detected_items": ["acqua"]},
            ledger=self.ledger,
        )
        self.assertFalse(res["ok"])
        self.assertEqual(res["status"], "item_not_found")
        self.assertEqual([s["phase"] for s in res["steps"]], ["verify_workspace_clear", "open_source", "close_source"])

    def test_estop_scope_and_revocation_block_actuation(self):
        # ESP32 has no actuator scope
        with self.assertRaises(mesh_provisioner.ScopeEscalationError):
            robot_orchestrator.dispatch_robot_task("Satellite Salotto", "fetch_item", item="birra", ledger=self.ledger)

        # Engaged E-Stop blocks Ferro Vecchio immediately
        guard = embodiment_safety.SafetyGuard(embodiment_id="comau_edo")
        guard.trigger_estop("emergency_button", operator="admin")
        with self.assertRaises(embodiment_safety.SafetyViolation):
            robot_orchestrator.dispatch_robot_task("Ferro Vecchio", "fetch_item", item="birra", source="frigo", ledger=self.ledger)
        guard.reset_estop(operator="admin")

        # Revoked node cannot be resolved or commanded
        self.ledger.revoke_node("ferro-vecchio", "maintenance")
        with self.assertRaises(robot_orchestrator.RobotTaskError):
            robot_orchestrator.dispatch_robot_task("Ferro Vecchio", "fetch_item", item="birra", ledger=self.ledger)


if __name__ == "__main__":
    unittest.main()
