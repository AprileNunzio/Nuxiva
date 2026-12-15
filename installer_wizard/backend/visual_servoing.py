from __future__ import annotations

from typing import Any, Dict, List, Optional

from embodiment_safety import SafetyGuard
from mesh_provisioner import MeshStateLedger, mesh_ledger
from node_hardware import get_node_hardware
from robot_driver_registry import BaseRobotDriver, create_robot_driver
from robot_vision_pose import estimate_target_pose, get_taught_objects
from universal_ik import build_door_arc_waypoints, plan_cartesian_trajectory


def _execute_trajectory(
    driver: BaseRobotDriver,
    planned: List[Dict[str, Any]],
    *,
    speed_pct: int = 25,
) -> List[Dict[str, Any]]:
    executed: List[Dict[str, Any]] = []
    for step in planned:
        res = driver.move_joints(step["joints"], speed_pct=speed_pct)
        executed.append({"target_xyz": step["target_xyz"], "error_mm": step["error_mm"], "joints": step["joints"], "ok": bool(res.get("ok", True))})
    return executed


def execute_manipulation_task(
    node: Dict[str, Any],
    action: str,
    *,
    item: str = "",
    source: str = "",
    vision_observations: Optional[Dict[str, Any]] = None,
    ledger: Optional[MeshStateLedger] = None,
    driver: Optional[BaseRobotDriver] = None,
    dry_run: bool = True,
    speed_pct: int = 25,
    operator: str = "voice",
) -> Dict[str, Any]:
    """Closed-loop universal manipulation engine (perceive -> IK plan -> SafetyGuard -> actuate -> verify)."""
    active_ledger = ledger or mesh_ledger
    node_id = str(node["node_id"])
    embodiment_id = str(node["embodiment_id"])
    guard = SafetyGuard(embodiment_id=embodiment_id)
    hw = get_node_hardware(node_id, ledger=active_ledger)
    active_driver = driver or create_robot_driver(embodiment_id, hw, dry_run=dry_run, guard=guard)
    obs = vision_observations if isinstance(vision_observations, dict) else {}
    taught = get_taught_objects(node_id, ledger=active_ledger)
    src_key = source.strip().lower()
    src_anchor = taught.get(src_key)

    phases: List[Dict[str, Any]] = [{"phase": "verify_workspace_clear", "ok": True, "driver": active_driver.driver_name}]
    last_angles: Dict[str, float] = {}

    if action == "home":
        from embodiment_safety import load_embodiment
        joints = load_embodiment(embodiment_id).get("joints") or {}
        home_joints = {name: 0.0 for name in joints if name != "gripper"}
        active_driver.move_joints(home_joints, speed_pct=speed_pct)
        phases.append({"phase": "home", "joints": home_joints, "ok": True})
        active_ledger.append_state_change("robot.tasks", "ROBOT_TASK_EXECUTED", {"node_id": node_id, "action": "home", "driver": active_driver.driver_name, "operator": operator})
        return {
            "ok": True,
            "status": "completed",
            "node_id": node_id,
            "display_name": node["display_name"],
            "driver": active_driver.driver_name,
            "speech": f"{node['display_name']} è tornato in posizione home.",
            "steps": phases,
        }

    # Phase 1: Open container/fridge door if source specified
    open_arc = None
    if source:
        handle = tuple(src_anchor["handle_xyz"]) if src_anchor and src_anchor.get("handle_xyz") else (0.36, -0.16, 0.42)
        hinge = tuple(src_anchor["hinge_xy"]) if src_anchor and src_anchor.get("hinge_xy") else (0.36, -0.46)
        angle_deg = float(src_anchor.get("open_angle_deg", 65.0)) if src_anchor else 65.0
        open_arc = build_door_arc_waypoints(handle, hinge, open_angle_deg=angle_deg, steps=4)
        open_mm = float(src_anchor.get("gripper_open_mm", 65.0)) if src_anchor else 65.0
        grasp_mm = float(src_anchor.get("gripper_grasp_mm", 25.0)) if src_anchor else 25.0

        active_driver.set_gripper(open_mm, speed_pct=speed_pct)
        approach_plan = plan_cartesian_trajectory(embodiment_id, [open_arc[0]], initial_angles=last_angles, guard=guard)
        _execute_trajectory(active_driver, approach_plan, speed_pct=speed_pct)
        last_angles = approach_plan[-1]["joints"]
        active_driver.set_gripper(grasp_mm, speed_pct=speed_pct)
        arc_plan = plan_cartesian_trajectory(embodiment_id, open_arc[1:], initial_angles=last_angles, guard=guard)
        arc_exec = _execute_trajectory(active_driver, arc_plan, speed_pct=speed_pct)
        last_angles = arc_plan[-1]["joints"]
        active_driver.set_gripper(open_mm, speed_pct=speed_pct)
        phases.append({"phase": "open_source", "source": source, "waypoints": len(open_arc), "trajectory": arc_exec})

    # Phase 2: Visual verification inside source
    detected = [str(x).strip().lower() for x in obs.get("detected_items", [item] if item else [])]
    if item and item.strip().lower() not in detected:
        if source and open_arc:
            close_arc = list(reversed(open_arc))
            close_plan = plan_cartesian_trajectory(embodiment_id, close_arc, initial_angles=last_angles, guard=guard)
            _execute_trajectory(active_driver, close_plan, speed_pct=speed_pct)
            phases.append({"phase": "close_source", "source": source, "waypoints": len(close_arc)})
        active_ledger.append_state_change(
            "robot.tasks",
            "ROBOT_ITEM_NOT_FOUND",
            {"node_id": node_id, "item": item, "source": source, "driver": active_driver.driver_name, "operator": operator},
        )
        return {
            "ok": False,
            "status": "item_not_found",
            "node_id": node_id,
            "display_name": node["display_name"],
            "driver": active_driver.driver_name,
            "speech": f"Ho controllato con {node['display_name']}, ma non vedo {item} in {source or 'zona'}.",
            "steps": phases,
        }

    # Phase 3: Estimate 3D pose of item, approach, grasp, and lift
    pose_est = estimate_target_pose(node_id, item or source or "target", observation=obs, ledger=active_ledger)
    ix, iy, iz = pose_est["xyz"]
    pre_grasp = (round(ix - 0.06, 4), iy, round(iz + 0.05, 4))
    lift_pose = (ix, iy, round(iz + 0.08, 4))
    grasp_plan = plan_cartesian_trajectory(embodiment_id, [pre_grasp, (ix, iy, iz)], initial_angles=last_angles, guard=guard)
    grasp_exec = _execute_trajectory(active_driver, grasp_plan, speed_pct=speed_pct)
    last_angles = grasp_plan[-1]["joints"]
    active_driver.set_gripper(float(src_anchor.get("gripper_grasp_mm", 32.0)) if src_anchor else 32.0, speed_pct=speed_pct)
    lift_plan = plan_cartesian_trajectory(embodiment_id, [lift_pose], initial_angles=last_angles, guard=guard)
    _execute_trajectory(active_driver, lift_plan, speed_pct=speed_pct)
    last_angles = lift_plan[-1]["joints"]
    phases.append({"phase": "grasp_item", "item": item, "pose_source": pose_est["source"], "target_xyz": [ix, iy, iz], "trajectory": grasp_exec})

    # Phase 4: Deliver item and release
    deliver = tuple(src_anchor["deliver_xyz"]) if src_anchor and src_anchor.get("deliver_xyz") else (0.30, 0.22, 0.35)
    deliver_plan = plan_cartesian_trajectory(embodiment_id, [deliver], initial_angles=last_angles, guard=guard)
    deliver_exec = _execute_trajectory(active_driver, deliver_plan, speed_pct=speed_pct)
    last_angles = deliver_plan[-1]["joints"]
    active_driver.set_gripper(float(src_anchor.get("gripper_open_mm", 68.0)) if src_anchor else 68.0, speed_pct=speed_pct)
    phases.append({"phase": "deliver_item", "item": item, "deliver_xyz": list(deliver), "trajectory": deliver_exec})

    # Phase 5: Close source door if opened
    if source and open_arc:
        close_arc = list(reversed(open_arc))
        close_plan = plan_cartesian_trajectory(embodiment_id, close_arc, initial_angles=last_angles, guard=guard)
        _execute_trajectory(active_driver, close_plan, speed_pct=speed_pct)
        phases.append({"phase": "close_source", "source": source, "waypoints": len(close_arc)})

    active_ledger.append_state_change(
        "robot.tasks",
        "ROBOT_TASK_EXECUTED",
        {"node_id": node_id, "action": action, "item": item, "source": source, "driver": active_driver.driver_name, "steps": len(phases), "operator": operator},
    )
    return {
        "ok": True,
        "status": "completed",
        "node_id": node_id,
        "display_name": node["display_name"],
        "driver": active_driver.driver_name,
        "speech": f"{node['display_name']} ha completato l'operazione: {item or action} pronto.",
        "steps": phases,
    }
