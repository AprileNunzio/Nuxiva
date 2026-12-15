from __future__ import annotations

import math
import xml.etree.ElementTree as ET
from dataclasses import dataclass
from pathlib import Path
from typing import Any, Dict, List, Optional, Sequence, Tuple

from embodiment_safety import SafetyGuard, load_embodiment

Vec3 = Tuple[float, float, float]
Mat3 = Tuple[Tuple[float, float, float], Tuple[float, float, float], Tuple[float, float, float]]

_I3: Mat3 = ((1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0))


@dataclass(frozen=True)
class KinematicJoint:
    name: str
    joint_type: str
    origin_xyz: Vec3
    axis: Vec3
    lower: float
    upper: float
    velocity: float
    effort: float


def _parse_vec3(raw: Optional[str], default: Vec3) -> Vec3:
    if not raw:
        return default
    parts = [float(x) for x in raw.strip().split()]
    return (parts[0], parts[1], parts[2]) if len(parts) == 3 else default


def _mat_mul(a: Mat3, b: Mat3) -> Mat3:
    return tuple(
        tuple(sum(a[i][k] * b[k][j] for k in range(3)) for j in range(3))
        for i in range(3)
    )  # type: ignore[return-value]


def _mat_vec(m: Mat3, v: Vec3) -> Vec3:
    return (
        m[0][0] * v[0] + m[0][1] * v[1] + m[0][2] * v[2],
        m[1][0] * v[0] + m[1][1] * v[1] + m[1][2] * v[2],
        m[2][0] * v[0] + m[2][1] * v[1] + m[2][2] * v[2],
    )


def _rot_axis(axis: Vec3, theta: float) -> Mat3:
    norm = math.sqrt(axis[0] ** 2 + axis[1] ** 2 + axis[2] ** 2)
    if norm < 1e-9 or abs(theta) < 1e-12:
        return _I3
    x, y, z = axis[0] / norm, axis[1] / norm, axis[2] / norm
    c, s = math.cos(theta), math.sin(theta)
    t = 1.0 - c
    return (
        (t * x * x + c, t * x * y - s * z, t * x * z + s * y),
        (t * x * y + s * z, t * y * y + c, t * y * z - s * x),
        (t * x * z - s * y, t * y * z + s * x, t * z * z + c),
    )


def load_kinematic_chain(urdf_path: Path) -> List[KinematicJoint]:
    """Parse any standard URDF into an ordered kinematic chain (auto-infers defaults for minimal URDFs)."""
    tree = ET.parse(urdf_path)
    root = tree.getroot()
    default_axes = [(0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)]
    chain: List[KinematicJoint] = []
    rev_idx = 0
    for joint in root.findall("joint"):
        jtype = (joint.attrib.get("type") or "fixed").strip().lower()
        name = (joint.attrib.get("name") or "").strip()
        if not name or jtype not in ("revolute", "continuous", "prismatic"):
            continue
        lim = joint.find("limit")
        lower = float(lim.attrib.get("lower", "-3.14")) if lim is not None else -3.14
        upper = float(lim.attrib.get("upper", "3.14")) if lim is not None else 3.14
        vel = float(lim.attrib.get("velocity", "1.0")) if lim is not None else 1.0
        eff = float(lim.attrib.get("effort", "10.0")) if lim is not None else 10.0

        origin_el = joint.find("origin")
        axis_el = joint.find("axis")
        if jtype in ("revolute", "continuous"):
            fallback_xyz = (0.0, 0.0, 0.18 if rev_idx > 0 else 0.15)
            fallback_axis = default_axes[rev_idx % len(default_axes)]
            rev_idx += 1
        else:
            fallback_xyz = (0.0, 0.0, 0.08)
            fallback_axis = (1.0, 0.0, 0.0)

        xyz = _parse_vec3(origin_el.attrib.get("xyz") if origin_el is not None else None, fallback_xyz)
        axis = _parse_vec3(axis_el.attrib.get("xyz") if axis_el is not None else None, fallback_axis)
        chain.append(KinematicJoint(name, jtype, xyz, axis, lower, upper, vel, eff))
    return chain


def load_embodiment_chain(embodiment_id: str) -> List[KinematicJoint]:
    emb = load_embodiment(embodiment_id)
    urdf_rel = str(emb.get("urdf") or "").strip()
    if not urdf_rel:
        raise ValueError(f"missing_urdf_for_embodiment:{embodiment_id}")
    urdf_path = Path(__file__).resolve().parents[2] / "embodiment" / str(emb["id"]) / urdf_rel
    if not urdf_path.exists():
        raise ValueError(f"missing_urdf_for_embodiment:{embodiment_id}")
    return load_kinematic_chain(urdf_path)


def forward_kinematics(chain: Sequence[KinematicJoint], angles: Dict[str, float]) -> Vec3:
    """Compute 3D end-effector position (x, y, z) in meters for any articulated chain."""
    pos = [0.0, 0.0, 0.0]
    rot: Mat3 = _I3
    for j in chain:
        step = _mat_vec(rot, j.origin_xyz)
        pos[0] += step[0]
        pos[1] += step[1]
        pos[2] += step[2]
        if j.joint_type in ("revolute", "continuous"):
            q = float(angles.get(j.name, 0.0))
            rot = _mat_mul(rot, _rot_axis(j.axis, q))
    # Add small end-effector tool offset if last revolute link has no gripper child
    if chain and chain[-1].joint_type in ("revolute", "continuous"):
        tip = _mat_vec(rot, (0.0, 0.0, 0.10))
        pos[0] += tip[0]
        pos[1] += tip[1]
        pos[2] += tip[2]
    return (round(pos[0], 5), round(pos[1], 5), round(pos[2], 5))


def _dist(a: Vec3, b: Vec3) -> float:
    return math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2)


def _solve_3x3(m: List[List[float]], b: List[float]) -> List[float]:
    a00, a01, a02 = m[0]
    a10, a11, a12 = m[1]
    a20, a21, a22 = m[2]
    det = (
        a00 * (a11 * a22 - a12 * a21)
        - a01 * (a10 * a22 - a12 * a20)
        + a02 * (a10 * a21 - a11 * a20)
    )
    if abs(det) < 1e-12:
        return [b[0], b[1], b[2]]
    inv_det = 1.0 / det
    c00 = (a11 * a22 - a12 * a21) * inv_det
    c01 = -(a01 * a22 - a02 * a21) * inv_det
    c02 = (a01 * a12 - a02 * a11) * inv_det
    c10 = -(a10 * a22 - a12 * a20) * inv_det
    c11 = (a00 * a22 - a02 * a20) * inv_det
    c12 = -(a00 * a12 - a02 * a10) * inv_det
    c20 = (a10 * a21 - a11 * a20) * inv_det
    c21 = -(a00 * a21 - a01 * a20) * inv_det
    c22 = (a00 * a11 - a01 * a10) * inv_det
    return [
        c00 * b[0] + c01 * b[1] + c02 * b[2],
        c10 * b[0] + c11 * b[1] + c12 * b[2],
        c20 * b[0] + c21 * b[1] + c22 * b[2],
    ]


def _solve_ik_once(
    chain: Sequence[KinematicJoint],
    arm_joints: Sequence[KinematicJoint],
    target_xyz: Vec3,
    seed: Dict[str, float],
    max_iter: int,
    tol_m: float,
    damping: float,
) -> Dict[str, Any]:
    q = {j.name: max(j.lower, min(j.upper, float(seed.get(j.name, 0.0)))) for j in arm_joints}
    eps = 1e-4
    lam2 = damping * damping
    for _ in range(max_iter):
        cur = forward_kinematics(chain, q)
        err = [target_xyz[0] - cur[0], target_xyz[1] - cur[1], target_xyz[2] - cur[2]]
        if math.sqrt(err[0] ** 2 + err[1] ** 2 + err[2] ** 2) <= tol_m:
            break
        cols: List[Vec3] = []
        for j in arm_joints:
            orig = q[j.name]
            q[j.name] = min(j.upper, orig + eps) if orig + eps <= j.upper else max(j.lower, orig - eps)
            delta = q[j.name] - orig
            if abs(delta) < 1e-9:
                cols.append((0.0, 0.0, 0.0))
            else:
                nxt = forward_kinematics(chain, q)
                cols.append(((nxt[0] - cur[0]) / delta, (nxt[1] - cur[1]) / delta, (nxt[2] - cur[2]) / delta))
            q[j.name] = orig
        a = [[lam2 if r == c else 0.0 for c in range(3)] for r in range(3)]
        for col in cols:
            for r in range(3):
                for c in range(3):
                    a[r][c] += col[r] * col[c]
        y = _solve_3x3(a, err)
        for i, j in enumerate(arm_joints):
            dq = max(-0.35, min(0.35, cols[i][0] * y[0] + cols[i][1] * y[1] + cols[i][2] * y[2]))
            q[j.name] = max(j.lower, min(j.upper, q[j.name] + dq))

    achieved = forward_kinematics(chain, q)
    err_m = _dist(achieved, target_xyz)
    return {
        "converged": err_m <= max(tol_m * 4.0, 0.015),
        "error_mm": round(err_m * 1000.0, 2),
        "target_xyz": [round(target_xyz[0], 4), round(target_xyz[1], 4), round(target_xyz[2], 4)],
        "achieved_xyz": [round(achieved[0], 4), round(achieved[1], 4), round(achieved[2], 4)],
        "joints": {k: round(v, 4) for k, v in q.items()},
    }


def solve_ik(
    chain: Sequence[KinematicJoint],
    target_xyz: Vec3,
    *,
    initial_angles: Optional[Dict[str, float]] = None,
    max_iter: int = 80,
    tol_m: float = 0.002,
    damping: float = 0.06,
) -> Dict[str, Any]:
    """Universal multi-start 3x3 Damped Least Squares (Levenberg-Marquardt) IK solver for any DOF robot arm."""
    arm_joints = [j for j in chain if j.joint_type in ("revolute", "continuous")]
    if not arm_joints:
        raise ValueError("kinematic_chain_has_no_arm_joints")

    yaw_hint = math.atan2(target_xyz[1], target_xyz[0])
    seed1 = (
        dict(initial_angles)
        if initial_angles
        else {j.name: (yaw_hint if i == 0 else (0.35 if i == 1 else (-0.85 if i == 2 else (0.5 if i == 4 else 0.0)))) for i, j in enumerate(arm_joints)}
    )
    best = _solve_ik_once(chain, arm_joints, target_xyz, seed1, max_iter, tol_m, damping)
    if best["converged"]:
        return best

    seed2 = {j.name: (yaw_hint if i == 0 else (0.45 if i == 1 else (0.55 if i == 2 else 0.2))) for i, j in enumerate(arm_joints)}
    alt = _solve_ik_once(chain, arm_joints, target_xyz, seed2, max_iter, tol_m, damping)
    return alt if alt["error_mm"] < best["error_mm"] else best


def plan_cartesian_trajectory(
    embodiment_id: str,
    waypoints_xyz: Sequence[Vec3],
    *,
    initial_angles: Optional[Dict[str, float]] = None,
    speed_rad_s: float = 0.6,
    guard: Optional[SafetyGuard] = None,
) -> List[Dict[str, Any]]:
    """Solve IK for a sequence of 3D Cartesian waypoints and validate every joint through SafetyGuard."""
    chain = load_embodiment_chain(embodiment_id)
    active_guard = guard or SafetyGuard(embodiment_id=embodiment_id)
    prev = dict(initial_angles or {})
    planned: List[Dict[str, Any]] = []
    for xyz in waypoints_xyz:
        sol = solve_ik(chain, (float(xyz[0]), float(xyz[1]), float(xyz[2])), initial_angles=prev)
        for jname, pos in sol["joints"].items():
            active_guard.validate_joint_command(jname, position_rad=pos, velocity_rad_s=speed_rad_s)
        prev = sol["joints"]
        planned.append(sol)
    return planned


def build_door_arc_waypoints(
    handle_xyz: Vec3,
    hinge_xy: Tuple[float, float],
    open_angle_deg: float = 75.0,
    steps: int = 5,
) -> List[Vec3]:
    """Generate smooth circular-arc 3D waypoints to open or close a hinged door (fridge, cabinet)."""
    hx, hy, hz = handle_xyz
    cx, cy = hinge_xy
    rx, ry = hx - cx, hy - cy
    radius = math.sqrt(rx * rx + ry * ry)
    if radius < 0.02:
        return [handle_xyz]
    base_angle = math.atan2(ry, rx)
    sweep = math.radians(open_angle_deg)
    out: List[Vec3] = []
    n = max(2, int(steps))
    for i in range(n):
        frac = i / (n - 1)
        ang = base_angle + sweep * frac
        out.append((round(cx + radius * math.cos(ang), 4), round(cy + radius * math.sin(ang), 4), round(hz, 4)))
    return out
