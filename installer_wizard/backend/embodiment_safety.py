from __future__ import annotations

import json
import os
import time
import tomllib
import xml.etree.ElementTree as ET
from pathlib import Path
from typing import Any

from config import STATE_DIR

REPO_ROOT = Path(__file__).resolve().parents[2]
EMBODIMENT_DIR = REPO_ROOT / "embodiment"


class SafetyViolation(ValueError):
    """Raised when an actuator command violates E-Stop or hardware joint safety limits."""


def _estop_file() -> Path:
    return Path(os.environ.get("NUXIVA_ESTOP_FILE", str(STATE_DIR / "estop.json")))


def parse_urdf_limits(urdf_path: Path) -> dict[str, dict[str, float]]:
    """Extract revolute/prismatic joint safety limits from a standard URDF XML file."""
    if not urdf_path.is_file():
        return {}
    tree = ET.parse(str(urdf_path))
    root = tree.getroot()
    joints: dict[str, dict[str, float]] = {}
    for joint in root.findall("joint"):
        name = joint.attrib.get("name", "").strip()
        limit = joint.find("limit")
        if not name or limit is None:
            continue
        joints[name] = {
            "lower": float(limit.attrib.get("lower", "-3.14159")),
            "upper": float(limit.attrib.get("upper", "3.14159")),
            "effort": float(limit.attrib.get("effort", "10.0")),
            "velocity": float(limit.attrib.get("velocity", "1.0")),
        }
    return joints


def load_embodiment(embodiment_id: str | None = None, base_dir: Path | None = None) -> dict[str, Any]:
    root = base_dir or EMBODIMENT_DIR
    eid = embodiment_id or os.environ.get("NUXIVA_EMBODIMENT", "pc_linux")
    cfg_path = root / eid / "embodiment.toml"
    if not cfg_path.is_file():
        cfg_path = root / "pc_linux" / "embodiment.toml"
    parsed = tomllib.loads(cfg_path.read_text(encoding="utf-8")) if cfg_path.is_file() else {}
    meta = parsed.get("embodiment") if isinstance(parsed.get("embodiment"), dict) else {"id": eid, "name": eid, "kind": "workstation"}
    safety = parsed.get("safety") if isinstance(parsed.get("safety"), dict) else {}
    drivers = parsed.get("drivers") if isinstance(parsed.get("drivers"), dict) else {}

    urdf_rel = str(meta.get("urdf", "")).strip()
    joints = parse_urdf_limits(cfg_path.parent / urdf_rel) if urdf_rel else {}

    return {
        "id": str(meta.get("id", eid)),
        "name": str(meta.get("name", eid)),
        "kind": str(meta.get("kind", "workstation")),
        "urdf": urdf_rel,
        "drivers": list(drivers.get("transports", [])),
        "safety": {
            "estop_required": bool(safety.get("estop_required", True)),
            "max_velocity_rad_s": float(safety.get("max_velocity_rad_s", 1.5)),
            "max_torque_nm": float(safety.get("max_torque_nm", 25.0)),
            "clamp_instead_of_reject": bool(safety.get("clamp_instead_of_reject", False)),
        },
        "joints": joints,
        "senses": parsed.get("senses", {}),
        "actions": parsed.get("actions", {}),
    }


def list_embodiments(base_dir: Path | None = None) -> list[dict[str, Any]]:
    root = base_dir or EMBODIMENT_DIR
    if not root.exists():
        return []
    out: list[dict[str, Any]] = []
    for cfg in sorted(root.glob("*/embodiment.toml")):
        out.append(load_embodiment(cfg.parent.name, base_dir=root))
    return out


class SafetyGuard:
    """Hardware-level reflex safety guard that sits below Mind and all Store algorithms."""

    def __init__(self, embodiment_id: str | None = None, base_dir: Path | None = None):
        self._embodiment_id = embodiment_id
        self._base_dir = base_dir

    def _read_estop(self) -> dict[str, Any]:
        p = _estop_file()
        if not p.is_file():
            return {"engaged": False, "reason": "", "updated_at": 0.0}
        try:
            return json.loads(p.read_text(encoding="utf-8"))
        except Exception:
            return {"engaged": True, "reason": "estop_state_corrupted", "updated_at": time.time()}

    def _write_estop(self, state: dict[str, Any]) -> None:
        p = _estop_file()
        p.parent.mkdir(parents=True, exist_ok=True)
        tmp = p.with_suffix(".tmp")
        tmp.write_text(json.dumps(state, indent=2) + "\n", encoding="utf-8")
        tmp.replace(p)

    def trigger_estop(self, reason: str, operator: str = "system") -> dict[str, Any]:
        state = {"engaged": True, "reason": str(reason or "manual_estop"), "operator": operator, "updated_at": time.time()}
        self._write_estop(state)
        return state

    def reset_estop(self, operator: str = "admin") -> dict[str, Any]:
        state = {"engaged": False, "reason": "", "operator": operator, "updated_at": time.time()}
        self._write_estop(state)
        return state

    def status(self) -> dict[str, Any]:
        emb = load_embodiment(self._embodiment_id, base_dir=self._base_dir)
        return {
            "active_embodiment": emb,
            "available_embodiments": [{"id": e["id"], "name": e["name"], "kind": e["kind"]} for e in list_embodiments(self._base_dir)],
            "estop": self._read_estop(),
        }

    def validate_joint_command(
        self,
        joint: str,
        *,
        position_rad: float,
        velocity_rad_s: float = 0.0,
        torque_nm: float = 0.0,
    ) -> dict[str, float | str]:
        estop = self._read_estop()
        if estop.get("engaged"):
            raise SafetyViolation(f"estop_engaged:{estop.get('reason', '')}")

        emb = load_embodiment(self._embodiment_id, base_dir=self._base_dir)
        joints = emb["joints"]
        if joint not in joints:
            raise SafetyViolation(f"unknown_joint:{joint}")

        lim = joints[joint]
        safety = emb["safety"]
        max_vel = min(lim["velocity"], safety["max_velocity_rad_s"])
        max_trq = min(lim["effort"], safety["max_torque_nm"])

        if not (lim["lower"] <= position_rad <= lim["upper"]):
            if safety["clamp_instead_of_reject"]:
                position_rad = max(lim["lower"], min(lim["upper"], position_rad))
            else:
                raise SafetyViolation(f"position_out_of_bounds:{joint}:{position_rad}")

        if abs(velocity_rad_s) > max_vel:
            if safety["clamp_instead_of_reject"]:
                velocity_rad_s = max(-max_vel, min(max_vel, velocity_rad_s))
            else:
                raise SafetyViolation(f"velocity_exceeded:{joint}:{velocity_rad_s}>{max_vel}")

        if abs(torque_nm) > max_trq:
            if safety["clamp_instead_of_reject"]:
                torque_nm = max(-max_trq, min(max_trq, torque_nm))
            else:
                raise SafetyViolation(f"torque_exceeded:{joint}:{torque_nm}>{max_trq}")

        return {
            "joint": joint,
            "position_rad": float(position_rad),
            "velocity_rad_s": float(velocity_rad_s),
            "torque_nm": float(torque_nm),
        }


safety_guard = SafetyGuard()
