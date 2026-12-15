from __future__ import annotations

import json
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
BACKEND = ROOT / "installer_wizard" / "backend"
if str(BACKEND) not in sys.path:
    sys.path.insert(0, str(BACKEND))

from embodiment_safety import SafetyGuard, SafetyViolation
from mesh_provisioner import MeshStateLedger
from node_calibration import run_node_calibration
from robot_driver_registry import (
    ComauEdoAdapter,
    HttpRestRobotDriver,
    RosBridgeRobotDriver,
    SerialGcodeRobotDriver,
    SimulatedRobotDriver,
    create_robot_driver,
)
from robot_orchestrator import dispatch_robot_task
from robot_vision_pose import detect_item_with_ollama_vlm, estimate_target_pose, save_taught_object
from universal_ik import build_door_arc_waypoints, forward_kinematics, load_embodiment_chain, load_kinematic_chain, solve_ik


class UniversalRobotStackTests(unittest.TestCase):
    def test_universal_ik_solves_comau_edo_and_generic_4dof_hobby_arm(self):
        # 1. Comau e.DO 6-DOF URDF
        chain = load_embodiment_chain("comau_edo")
        target = (0.35, -0.15, 0.55)
        sol = solve_ik(chain, target)
        self.assertTrue(sol["converged"], f"e.DO IK did not converge: {sol}")
        self.assertLess(sol["error_mm"], 15.0)
        fk = forward_kinematics(chain, sol["joints"])
        self.assertAlmostEqual(fk[0], target[0], delta=0.02)

        # 2. Generic 4-DOF cheap hobby robot URDF
        hobby_urdf = """<?xml version="1.0"?>
        <robot name="hobby_4dof">
          <link name="base"/><link name="l1"/><link name="l2"/><link name="l3"/><link name="l4"/>
          <joint name="base_yaw" type="revolute"><parent link="base"/><child link="l1"/><origin xyz="0 0 0.12"/><axis xyz="0 0 1"/><limit lower="-3.14" upper="3.14" effort="5" velocity="1.5"/></joint>
          <joint name="shoulder" type="revolute"><parent link="l1"/><child link="l2"/><origin xyz="0 0 0.05"/><axis xyz="0 1 0"/><limit lower="-1.57" upper="1.57" effort="5" velocity="1.5"/></joint>
          <joint name="elbow" type="revolute"><parent link="l2"/><child link="l3"/><origin xyz="0 0 0.22"/><axis xyz="0 1 0"/><limit lower="-1.57" upper="1.57" effort="5" velocity="1.5"/></joint>
          <joint name="wrist" type="revolute"><parent link="l3"/><child link="l4"/><origin xyz="0 0 0.20"/><axis xyz="0 1 0"/><limit lower="-1.57" upper="1.57" effort="3" velocity="2.0"/></joint>
        </robot>"""
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "hobby.urdf"
            p.write_text(hobby_urdf, encoding="utf-8")
            hobby_chain = load_kinematic_chain(p)
            sol_h = solve_ik(hobby_chain, (0.25, 0.10, 0.30))
            self.assertTrue(sol_h["converged"], f"Hobby 4-DOF IK did not converge: {sol_h}")
            self.assertEqual(len(sol_h["joints"]), 4)

    def test_door_arc_waypoints_preserve_hinge_radius(self):
        arc = build_door_arc_waypoints((0.36, -0.16, 0.42), (0.36, -0.46), open_angle_deg=70.0, steps=5)
        self.assertEqual(len(arc), 5)
        for pt in arc:
            r = ((pt[0] - 0.36) ** 2 + (pt[1] - (-0.46)) ** 2) ** 0.5
            self.assertAlmostEqual(r, 0.30, places=3)
            self.assertEqual(pt[2], 0.42)

    def test_all_universal_driver_adapters_execute_under_safety_guard(self):
        sent_edo, sent_ros, sent_ser, sent_http = [], [], [], []
        drivers = [
            SimulatedRobotDriver("comau_edo"),
            ComauEdoAdapter("comau_edo", transport=lambda f: sent_edo.append(f) or {"ok": True}),
            RosBridgeRobotDriver("comau_edo", transport=lambda f: sent_ros.append(f) or {"ok": True}),
            SerialGcodeRobotDriver("comau_edo", transport=lambda line: sent_ser.append(line) or {"ok": True}),
            HttpRestRobotDriver("comau_edo", transport=lambda url, body: sent_http.append((url, body)) or {"ok": True}),
        ]
        for drv in drivers:
            r1 = drv.move_joints({"j1": 0.2, "j2": 0.1, "j3": -0.2}, speed_pct=25)
            r2 = drv.set_gripper(40.0, speed_pct=30)
            self.assertTrue(r1["ok"])
            self.assertTrue(r2["ok"])
        self.assertEqual(len(sent_edo), 2)
        self.assertEqual(len(sent_ros), 2)
        self.assertTrue(sent_ser[0].startswith("G1 "))
        self.assertTrue(sent_http[0][0].endswith("/joints/move"))

        # Dry-run factory always returns simulated twin
        sim = create_robot_driver("comau_edo", {"driver": "comau_edo", "host": "192.168.12.1"}, dry_run=True)
        self.assertEqual(sim.driver_name, "simulated")

    def test_vlm_detection_hand_eye_and_closed_loop_beer_from_fridge(self):
        with tempfile.TemporaryDirectory() as tmp:
            ledger = MeshStateLedger(ledger_path=Path(tmp) / "ledger.jsonl")
            ledger.enroll_node(
                "rpi-cucina",
                "comau_edo",
                "fp_ferro_vecchio",
                display_name="Ferro Vecchio",
                aliases=["il braccio", "edo"],
                room="cucina",
                nearby_objects=["frigo"],
            )
            run_node_calibration("rpi-cucina", "hand_eye", ledger=ledger)
            save_taught_object(
                "rpi-cucina",
                "frigo",
                {
                    "handle_xyz": [0.36, -0.16, 0.42],
                    "hinge_xy": [0.36, -0.46],
                    "open_angle_deg": 65.0,
                    "interior_xyz": [0.40, 0.0, 0.36],
                    "deliver_xyz": [0.30, 0.22, 0.35],
                },
                ledger=ledger,
            )

            # Simulate Ollama Gemma-4 VLM locating a beer bottle in the webcam frame
            vlm = detect_item_with_ollama_vlm(
                b"fake-jpeg-frame",
                "birra",
                requester=lambda _u, _b: {"response": json.dumps({"found": True, "bbox_norm": [0.45, 0.40, 0.55, 0.60], "confidence": 0.93})},
            )
            self.assertTrue(vlm["found"])
            pose = estimate_target_pose("rpi-cucina", "birra", observation={"pixel": vlm["pixel"]}, ledger=ledger)
            self.assertEqual(pose["source"], "hand_eye_2d")

            # Execute full closed-loop manipulation via voice name "Ferro Vecchio"
            res = dispatch_robot_task(
                "Ferro Vecchio",
                "fetch_item",
                item="birra",
                source="frigo",
                vision_observations={"workspace_clear": True, "detected_items": ["birra"], "pixel": vlm["pixel"]},
                ledger=ledger,
            )
            self.assertTrue(res["ok"])
            self.assertEqual(res["status"], "completed")
            phases = [s["phase"] for s in res["steps"]]
            self.assertEqual(phases, ["verify_workspace_clear", "open_source", "grasp_item", "deliver_item", "close_source"])

            # Verify missing item triggers automatic door close
            miss = dispatch_robot_task(
                "il braccio",
                "fetch_item",
                item="birra",
                source="frigo",
                vision_observations={"workspace_clear": True, "detected_items": ["latte"]},
                ledger=ledger,
            )
            self.assertFalse(miss["ok"])
            self.assertEqual(miss["status"], "item_not_found")
            self.assertIn("close_source", [s["phase"] for s in miss["steps"]])

            # Verify E-Stop blocks movement immediately
            guard = SafetyGuard(embodiment_id="comau_edo")
            guard.trigger_estop("test_estop")
            try:
                with self.assertRaises(SafetyViolation):
                    dispatch_robot_task("Ferro Vecchio", "fetch_item", item="birra", source="frigo", ledger=ledger)
            finally:
                guard.reset_estop("test_cleanup")


if __name__ == "__main__":
    unittest.main()
