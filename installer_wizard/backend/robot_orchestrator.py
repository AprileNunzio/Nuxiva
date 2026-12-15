from __future__ import annotations

from typing import Any

from embodiment_safety import SafetyGuard, SafetyViolation
from mesh_provisioner import MeshStateLedger, mesh_ledger


class RobotTaskError(ValueError):
    """Raised when a robot task cannot be resolved or safely planned."""


# Safe nominal joint waypoints for a 6-axis Comau e.DO arm (all validated by SafetyGuard + URDF).
_WAYPOINTS: dict[str, list[tuple[str, float, float, float]]] = {
    "open_source": [
        ("j1", 0.35, 0.8, 10.0),
        ("j2", 0.45, 0.8, 12.0),
        ("j3", -0.40, 0.8, 10.0),
        ("gripper", 0.06, 0.15, 4.0),
    ],
    "grasp_item": [
        ("j1", 0.40, 0.6, 8.0),
        ("j2", 0.60, 0.6, 10.0),
        ("j3", -0.55, 0.6, 8.0),
        ("gripper", 0.03, 0.10, 4.0),
    ],
    "deliver_item": [
        ("j1", -0.50, 0.8, 10.0),
        ("j2", 0.30, 0.8, 10.0),
        ("gripper", 0.07, 0.15, 3.0),
    ],
    "close_source": [
        ("j1", 0.30, 0.8, 10.0),
        ("j2", 0.20, 0.8, 10.0),
        ("j1", 0.0, 0.8, 8.0),
    ],
}


def _validate_phase(guard: SafetyGuard, phase: str) -> list[dict[str, Any]]:
    validated: list[dict[str, Any]] = []
    for joint, pos, vel, trq in _WAYPOINTS.get(phase, []):
        validated.append(
            guard.validate_joint_command(
                joint,
                position_rad=pos,
                velocity_rad_s=vel,
                torque_nm=trq,
            )
        )
    return validated


def dispatch_robot_task(
    target_name: str,
    action: str,
    *,
    item: str = "",
    source: str = "",
    vision_observations: dict[str, Any] | None = None,
    ledger: MeshStateLedger | None = None,
    operator: str = "voice",
) -> dict[str, Any]:
    """Resolve a named robot node (e.g. 'Ferro Vecchio'), validate every step via SafetyGuard, and record on the mesh ledger."""
    active_ledger = ledger or mesh_ledger
    node = active_ledger.resolve_node(target_name, required_scope="actuators.bounded")
    if node is None:
        raise RobotTaskError(f"robot_node_not_found:{target_name}")

    guard = SafetyGuard(embodiment_id=str(node["embodiment_id"]))
    obs = vision_observations if isinstance(vision_observations, dict) else {}
    executed_steps: list[dict[str, Any]] = []

    if action != "home":
        try:
            from mesh_sync import MeshSyncStore
            vitals = MeshSyncStore(ledger=active_ledger).get_remote_vitals(node["node_id"]) or {}
            reflexes = vitals.get("reflexes") if isinstance(vitals.get("reflexes"), dict) else {}
            if reflexes.get("block_heavy_tasks"):
                active_reflexes = list(reflexes.get("active") or [])
                active_ledger.append_state_change(
                    "robot.tasks",
                    "ROBOT_TASK_ABORTED",
                    {"node_id": node["node_id"], "action": action, "reason": "vitals_reflex", "reflexes": active_reflexes, "operator": operator},
                )
                return {
                    "ok": False,
                    "status": "aborted_vitals_reflex",
                    "node_id": node["node_id"],
                    "display_name": node["display_name"],
                    "reflexes": active_reflexes,
                    "speech": f"{node['display_name']} ha bloccato il compito per protezione vitale ({', '.join(active_reflexes)}).",
                    "steps": executed_steps,
                }
        except Exception:
            pass

    if not obs.get("workspace_clear", True):
        result = {
            "ok": False,
            "status": "aborted_obstacle",
            "node_id": node["node_id"],
            "display_name": node["display_name"],
            "speech": f"{node['display_name']} si è fermato: area di lavoro non libera.",
            "steps": executed_steps,
        }
        active_ledger.append_state_change(
            "robot.tasks",
            "ROBOT_TASK_ABORTED",
            {"node_id": node["node_id"], "action": action, "reason": "obstacle", "operator": operator},
        )
        return result

    try:
        executed_steps.append({"phase": "verify_workspace_clear", "ok": True})
        if action == "fetch_item":
            if source:
                executed_steps.append({"phase": "open_source", "source": source, "commands": _validate_phase(guard, "open_source")})

            detected = [str(x).strip().lower() for x in obs.get("detected_items", [item] if item else [])]
            if item and item.strip().lower() not in detected:
                if source:
                    executed_steps.append({"phase": "close_source", "source": source, "commands": _validate_phase(guard, "close_source")})
                active_ledger.append_state_change(
                    "robot.tasks",
                    "ROBOT_TASK_ITEM_MISSING",
                    {"node_id": node["node_id"], "item": item, "source": source, "operator": operator},
                )
                return {
                    "ok": False,
                    "status": "item_not_found",
                    "node_id": node["node_id"],
                    "display_name": node["display_name"],
                    "speech": f"{node['display_name']} non ha trovato «{item}» in «{source or 'zona'}».",
                    "steps": executed_steps,
                }

            executed_steps.append({"phase": "grasp_item", "item": item, "commands": _validate_phase(guard, "grasp_item")})
            executed_steps.append({"phase": "deliver_item", "item": item, "commands": _validate_phase(guard, "deliver_item")})
            if source:
                executed_steps.append({"phase": "close_source", "source": source, "commands": _validate_phase(guard, "close_source")})
        else:
            executed_steps.append({"phase": "home", "commands": _validate_phase(guard, "close_source")})
    except SafetyViolation as exc:
        active_ledger.append_state_change(
            "robot.tasks",
            "ROBOT_TASK_SAFETY_BLOCKED",
            {"node_id": node["node_id"], "action": action, "error": str(exc), "operator": operator},
        )
        raise

    active_ledger.append_state_change(
        "robot.tasks",
        "ROBOT_TASK_COMPLETED",
        {
            "node_id": node["node_id"],
            "display_name": node["display_name"],
            "action": action,
            "item": item,
            "source": source,
            "step_count": len(executed_steps),
            "operator": operator,
        },
    )
    return {
        "ok": True,
        "status": "completed",
        "node_id": node["node_id"],
        "display_name": node["display_name"],
        "embodiment_id": node["embodiment_id"],
        "speech": f"{node['display_name']} ha completato l'operazione ({item or action}).",
        "steps": executed_steps,
    }
