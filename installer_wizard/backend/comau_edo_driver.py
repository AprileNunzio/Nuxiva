from __future__ import annotations

import json
import socket
from pathlib import Path
from typing import Any, Callable, Dict, List, Optional

from embodiment_safety import SafetyGuard, SafetyViolation

DEFAULT_EDO_PORT = 9090
DEFAULT_EDO_URDF = Path(__file__).resolve().parents[2] / "embodiment" / "comau_edo" / "edo.urdf"


class EdoDriverError(RuntimeError):
    """Raised when the Comau e.DO transport cannot deliver a command."""


class ComauEdoDriver:
    """Safety-guarded ROSBridge/JSON-RPC driver for the Comau e.DO 6-axis + gripper arm."""

    def __init__(
        self,
        host: str = "192.168.12.1",
        port: int = DEFAULT_EDO_PORT,
        *,
        embodiment_id: str = "comau_edo",
        transport: Optional[Callable[[Dict[str, Any]], Dict[str, Any]]] = None,
    ) -> None:
        self.host = host
        self.port = int(port)
        self.guard = SafetyGuard(embodiment_id=embodiment_id)
        self._transport = transport
        self._sent_log: List[Dict[str, Any]] = []

    def move_joints(
        self,
        joint_positions_rad: Dict[str, float],
        *,
        speed_pct: int = 25,
    ) -> Dict[str, Any]:
        """Validate every joint against URDF limits & E-Stop, then send a ROSBridge move command."""
        if not 1 <= int(speed_pct) <= 100:
            raise SafetyViolation(f"speed_pct_out_of_range:{speed_pct}")
        max_vel = max(0.05, round((int(speed_pct) / 100.0) * 1.0, 3))
        for joint_name, position in joint_positions_rad.items():
            self.guard.validate_joint_command(joint_name, position_rad=float(position), velocity_rad_s=max_vel)

        ordered = [float(joint_positions_rad.get(f"j{i}", 0.0)) for i in range(1, 7)]
        frame = {
            "op": "publish",
            "topic": "/bridge_move",
            "msg": {
                "move_command": 77,
                "move_type": 74,
                "ovr": int(speed_pct),
                "target": {"data_type": 74, "joints_mask": 63, "joints_data": ordered},
            },
        }
        return self._dispatch(frame)

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        """Validate gripper stroke against URDF limits & E-Stop, then actuate gripper."""
        clamped = float(opening_mm)
        if not 0.0 <= clamped <= 80.0:
            raise SafetyViolation(f"gripper_opening_out_of_range:{clamped}")
        self.guard.validate_joint_command("gripper", position_rad=clamped / 1000.0, velocity_rad_s=0.05)
        frame = {
            "op": "publish",
            "topic": "/bridge_move",
            "msg": {
                "move_command": 77,
                "move_type": 74,
                "ovr": int(speed_pct),
                "target": {"data_type": 74, "joints_mask": 64, "joints_data": [0, 0, 0, 0, 0, 0, clamped]},
            },
        }
        return self._dispatch(frame)

    def emergency_stop(self, reason: str = "operator_estop") -> Dict[str, Any]:
        """Engage persistent E-Stop immediately and transmit zero-velocity halt."""
        self.guard.trigger_estop(reason)
        frame = {"op": "publish", "topic": "/bridge_move", "msg": {"move_command": 67, "reason": reason}}
        try:
            self._dispatch(frame)
        except EdoDriverError:
            pass
        return {"ok": True, "estop": True, "reason": reason}

    def _dispatch(self, frame: Dict[str, Any]) -> Dict[str, Any]:
        self._sent_log.append(frame)
        if self._transport is not None:
            return self._transport(frame)
        payload = (json.dumps(frame, separators=(",", ":")) + "\n").encode("utf-8")
        try:
            with socket.create_connection((self.host, self.port), timeout=2.0) as sock:
                sock.sendall(payload)
            return {"ok": True, "host": self.host, "port": self.port, "topic": frame.get("topic")}
        except OSError as exc:
            raise EdoDriverError(f"edo_unreachable:{self.host}:{self.port}:{exc}") from exc

    @property
    def sent_frames(self) -> List[Dict[str, Any]]:
        return list(self._sent_log)
