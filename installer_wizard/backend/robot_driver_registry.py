from __future__ import annotations

import json
import socket
import urllib.request
from typing import Any, Callable, Dict, List, Optional

from comau_edo_driver import ComauEdoDriver
from embodiment_safety import SafetyGuard, SafetyViolation

SUPPORTED_DRIVERS = ("simulated", "comau_edo", "rosbridge", "serial_gcode", "http_rest")


class RobotDriverError(RuntimeError):
    """Raised when a physical robot transport fails."""


class BaseRobotDriver:
    """Universal Hardware Abstraction Layer (HAL) for hobby, educational, and enterprise robots."""

    driver_name: str = "base"

    def __init__(self, embodiment_id: str, *, guard: Optional[SafetyGuard] = None) -> None:
        self.embodiment_id = embodiment_id
        self.guard = guard or SafetyGuard(embodiment_id=embodiment_id)
        self.joint_states: Dict[str, float] = {}
        self.gripper_mm: float = 0.0
        self.command_log: List[Dict[str, Any]] = []

    def _validate_joints(self, joints_rad: Dict[str, float], speed_pct: int) -> float:
        if not 1 <= int(speed_pct) <= 100:
            raise SafetyViolation(f"speed_pct_out_of_range:{speed_pct}")
        max_vel = max(0.05, round((int(speed_pct) / 100.0) * 1.0, 3))
        for jname, pos in joints_rad.items():
            self.guard.validate_joint_command(jname, position_rad=float(pos), velocity_rad_s=max_vel)
        return max_vel

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        raise NotImplementedError

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        raise NotImplementedError

    def emergency_stop(self, reason: str = "operator_estop") -> Dict[str, Any]:
        self.guard.trigger_estop(reason)
        return {"ok": True, "estop": True, "driver": self.driver_name, "reason": reason}


class SimulatedRobotDriver(BaseRobotDriver):
    """Zero-hardware digital twin for instant safe testing of any URDF robot."""

    driver_name = "simulated"

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        self._validate_joints(joints_rad, speed_pct)
        self.joint_states.update({k: round(float(v), 4) for k, v in joints_rad.items()})
        rec = {"cmd": "move_joints", "joints": dict(self.joint_states), "speed_pct": int(speed_pct)}
        self.command_log.append(rec)
        return {"ok": True, "driver": self.driver_name, "simulated": True, **rec}

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        from embodiment_safety import load_embodiment
        val = float(opening_mm)
        if not 0.0 <= val <= 120.0:
            raise SafetyViolation(f"gripper_opening_out_of_range:{val}")
        joints = load_embodiment(self.embodiment_id).get("joints") or {}
        if "gripper" in joints:
            self.guard.validate_joint_command("gripper", position_rad=val / 1000.0, velocity_rad_s=0.05)
        self.gripper_mm = round(val, 1)
        rec = {"cmd": "set_gripper", "opening_mm": self.gripper_mm, "speed_pct": int(speed_pct)}
        self.command_log.append(rec)
        return {"ok": True, "driver": self.driver_name, "simulated": True, **rec}


class ComauEdoAdapter(BaseRobotDriver):
    """Adapter wrapping ComauEdoDriver (Ethernet ROSBridge port 9090)."""

    driver_name = "comau_edo"

    def __init__(
        self,
        embodiment_id: str,
        *,
        host: str = "192.168.12.1",
        port: int = 9090,
        guard: Optional[SafetyGuard] = None,
        transport: Optional[Callable[[Dict[str, Any]], Dict[str, Any]]] = None,
    ) -> None:
        super().__init__(embodiment_id, guard=guard)
        self._edo = ComauEdoDriver(host=host, port=port, embodiment_id=embodiment_id, transport=transport)
        self._edo.guard = self.guard

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        res = self._edo.move_joints(joints_rad, speed_pct=speed_pct)
        self.joint_states.update(joints_rad)
        self.command_log.append({"cmd": "move_joints", "joints": dict(joints_rad), "speed_pct": speed_pct})
        return {"ok": True, "driver": self.driver_name, "response": res}

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        res = self._edo.set_gripper(opening_mm, speed_pct=speed_pct)
        self.gripper_mm = float(opening_mm)
        self.command_log.append({"cmd": "set_gripper", "opening_mm": opening_mm})
        return {"ok": True, "driver": self.driver_name, "response": res}

    def emergency_stop(self, reason: str = "operator_estop") -> Dict[str, Any]:
        return self._edo.emergency_stop(reason)


class RosBridgeRobotDriver(BaseRobotDriver):
    """Generic ROS1/ROS2 rosbridge_suite driver (UR3/UR5/UR10, Franka, xArm, Niryo, MoveIt)."""

    driver_name = "rosbridge"

    def __init__(
        self,
        embodiment_id: str,
        *,
        host: str = "127.0.0.1",
        port: int = 9090,
        topic: str = "/joint_trajectory_controller/joint_trajectory",
        gripper_topic: str = "/gripper_controller/command",
        guard: Optional[SafetyGuard] = None,
        transport: Optional[Callable[[Dict[str, Any]], Dict[str, Any]]] = None,
    ) -> None:
        super().__init__(embodiment_id, guard=guard)
        self.host, self.port = host, int(port)
        self.topic, self.gripper_topic = topic, gripper_topic
        self._transport = transport

    def _send(self, frame: Dict[str, Any]) -> Dict[str, Any]:
        self.command_log.append(frame)
        if self._transport is not None:
            return self._transport(frame)
        payload = (json.dumps(frame, separators=(",", ":")) + "\n").encode("utf-8")
        try:
            with socket.create_connection((self.host, self.port), timeout=2.5) as sock:
                sock.sendall(payload)
            return {"ok": True, "host": self.host, "port": self.port}
        except OSError as exc:
            raise RobotDriverError(f"rosbridge_unreachable:{self.host}:{self.port}:{exc}") from exc

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        self._validate_joints(joints_rad, speed_pct)
        names = sorted(joints_rad.keys())
        frame = {
            "op": "publish",
            "topic": self.topic,
            "msg": {"joint_names": names, "points": [{"positions": [float(joints_rad[n]) for n in names], "speed_pct": int(speed_pct)}]},
        }
        self.joint_states.update(joints_rad)
        return {"ok": True, "driver": self.driver_name, "response": self._send(frame)}

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        val = float(opening_mm)
        if not 0.0 <= val <= 120.0:
            raise SafetyViolation(f"gripper_opening_out_of_range:{val}")
        frame = {"op": "publish", "topic": self.gripper_topic, "msg": {"position_m": round(val / 1000.0, 4), "speed_pct": int(speed_pct)}}
        self.gripper_mm = val
        return {"ok": True, "driver": self.driver_name, "response": self._send(frame)}


class SerialGcodeRobotDriver(BaseRobotDriver):
    """Universal USB-Serial / ESP32 / Arduino / Dobot / hobby servo arm driver."""

    driver_name = "serial_gcode"

    def __init__(
        self,
        embodiment_id: str,
        *,
        serial_port: str = "/dev/ttyUSB0",
        baudrate: int = 115200,
        guard: Optional[SafetyGuard] = None,
        transport: Optional[Callable[[str], Dict[str, Any]]] = None,
    ) -> None:
        super().__init__(embodiment_id, guard=guard)
        self.serial_port = serial_port
        self.baudrate = int(baudrate)
        self._transport = transport

    def _write_line(self, line: str) -> Dict[str, Any]:
        self.command_log.append({"line": line})
        if self._transport is not None:
            return self._transport(line)
        try:
            with open(self.serial_port, "wb", buffering=0) as dev:
                dev.write((line.strip() + "\n").encode("ascii"))
            return {"ok": True, "serial_port": self.serial_port}
        except OSError as exc:
            raise RobotDriverError(f"serial_unreachable:{self.serial_port}:{exc}") from exc

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        self._validate_joints(joints_rad, speed_pct)
        tokens = " ".join(f"{k.upper()}{round(float(v), 4)}" for k, v in sorted(joints_rad.items()))
        line = f"G1 {tokens} F{int(speed_pct)}"
        self.joint_states.update(joints_rad)
        return {"ok": True, "driver": self.driver_name, "line": line, "response": self._write_line(line)}

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        val = float(opening_mm)
        if not 0.0 <= val <= 120.0:
            raise SafetyViolation(f"gripper_opening_out_of_range:{val}")
        line = f"M280 P0 S{round(val, 1)}"
        self.gripper_mm = val
        return {"ok": True, "driver": self.driver_name, "line": line, "response": self._write_line(line)}


class HttpRestRobotDriver(BaseRobotDriver):
    """Enterprise HTTP/JSON robot controller driver (UR Dashboard REST, Dobot HTTP, PLC gateways)."""

    driver_name = "http_rest"

    def __init__(
        self,
        embodiment_id: str,
        *,
        base_url: str = "http://127.0.0.1:8000",
        auth_token: str = "",
        guard: Optional[SafetyGuard] = None,
        transport: Optional[Callable[[str, Dict[str, Any]], Dict[str, Any]]] = None,
    ) -> None:
        super().__init__(embodiment_id, guard=guard)
        self.base_url = base_url.rstrip("/")
        self.auth_token = auth_token
        self._transport = transport

    def _post(self, path: str, body: Dict[str, Any]) -> Dict[str, Any]:
        url = f"{self.base_url}{path}"
        self.command_log.append({"url": url, "body": body})
        if self._transport is not None:
            return self._transport(url, body)
        headers = {"Content-Type": "application/json"}
        if self.auth_token:
            headers["Authorization"] = f"Bearer {self.auth_token}"
        req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8"), headers=headers, method="POST")
        try:
            with urllib.request.urlopen(req, timeout=4) as res:
                return json.loads(res.read().decode("utf-8"))
        except OSError as exc:
            raise RobotDriverError(f"http_robot_unreachable:{url}:{exc}") from exc

    def move_joints(self, joints_rad: Dict[str, float], *, speed_pct: int = 25) -> Dict[str, Any]:
        self._validate_joints(joints_rad, speed_pct)
        self.joint_states.update(joints_rad)
        return {"ok": True, "driver": self.driver_name, "response": self._post("/joints/move", {"joints": joints_rad, "speed_pct": int(speed_pct)})}

    def set_gripper(self, opening_mm: float, *, speed_pct: int = 30) -> Dict[str, Any]:
        val = float(opening_mm)
        if not 0.0 <= val <= 120.0:
            raise SafetyViolation(f"gripper_opening_out_of_range:{val}")
        self.gripper_mm = val
        return {"ok": True, "driver": self.driver_name, "response": self._post("/gripper", {"opening_mm": val, "speed_pct": int(speed_pct)})}


def create_robot_driver(
    embodiment_id: str,
    config: Optional[Dict[str, Any]] = None,
    *,
    dry_run: bool = False,
    guard: Optional[SafetyGuard] = None,
    transport: Any = None,
) -> BaseRobotDriver:
    """Instantiate the right safety-guarded driver for any robot (or simulated twin when dry_run=True)."""
    cfg = config if isinstance(config, dict) else {}
    if dry_run:
        return SimulatedRobotDriver(embodiment_id, guard=guard)
    kind = str(cfg.get("driver") or ("comau_edo" if embodiment_id == "comau_edo" and cfg.get("host") else "simulated")).strip().lower()
    if kind == "comau_edo":
        return ComauEdoAdapter(embodiment_id, host=str(cfg.get("host") or "192.168.12.1"), port=int(cfg.get("port") or 9090), guard=guard, transport=transport)
    if kind == "rosbridge":
        return RosBridgeRobotDriver(embodiment_id, host=str(cfg.get("host") or "127.0.0.1"), port=int(cfg.get("port") or 9090), topic=str(cfg.get("topic") or "/joint_trajectory_controller/joint_trajectory"), guard=guard, transport=transport)
    if kind == "serial_gcode":
        return SerialGcodeRobotDriver(embodiment_id, serial_port=str(cfg.get("serial_port") or "/dev/ttyUSB0"), baudrate=int(cfg.get("baudrate") or 115200), guard=guard, transport=transport)
    if kind == "http_rest":
        return HttpRestRobotDriver(embodiment_id, base_url=str(cfg.get("base_url") or "http://127.0.0.1:8000"), auth_token=str(cfg.get("auth_token") or ""), guard=guard, transport=transport)
    return SimulatedRobotDriver(embodiment_id, guard=guard)
