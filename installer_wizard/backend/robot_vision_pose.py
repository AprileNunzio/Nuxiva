from __future__ import annotations

import base64
import json
import time
import urllib.request
from typing import Any, Callable, Dict, Optional, Tuple

from mesh_provisioner import MeshStateLedger, mesh_ledger
from node_calibration import get_node_calibrations

Vec3 = Tuple[float, float, float]


def pixel_to_robot_xyz(
    pixel_uv: Tuple[float, float],
    transform: Dict[str, Any],
    *,
    z_override_m: Optional[float] = None,
) -> Vec3:
    """Convert a 2D camera pixel (u, v) into 3D robot-base meters using calibrated hand_eye transform."""
    sx = float(transform.get("scale_x", 0.001))
    sy = float(transform.get("scale_y", 0.001))
    off = transform.get("offset_m") or [0.0, 0.0, 0.25]
    ox, oy, oz = float(off[0]), float(off[1]), float(off[2])
    rx = ox + sx * float(pixel_uv[0])
    ry = oy + sy * float(pixel_uv[1])
    rz = float(z_override_m) if z_override_m is not None else oz
    return (round(rx, 4), round(ry, 4), round(rz, 4))


def save_taught_object(
    node_id: str,
    object_name: str,
    pose_data: Dict[str, Any],
    *,
    ledger: Optional[MeshStateLedger] = None,
    operator: str = "admin",
) -> Dict[str, Any]:
    """Persist a taught physical object/handle/door-arc (e.g. 'frigo') on the signed mesh ledger."""
    key = object_name.strip().lower()
    if not key:
        raise ValueError("object_name_required")
    active_ledger = ledger or mesh_ledger
    record = {
        "node_id": node_id,
        "object_name": key,
        "kind": str(pose_data.get("kind") or "container"),
        "handle_xyz": [round(float(v), 4) for v in (pose_data.get("handle_xyz") or [0.38, -0.18, 0.42])[:3]],
        "hinge_xy": [round(float(v), 4) for v in pose_data["hinge_xy"][:2]] if pose_data.get("hinge_xy") else None,
        "open_angle_deg": float(pose_data.get("open_angle_deg", 75.0)),
        "interior_xyz": [round(float(v), 4) for v in (pose_data.get("interior_xyz") or [0.42, 0.0, 0.36])[:3]],
        "deliver_xyz": [round(float(v), 4) for v in (pose_data.get("deliver_xyz") or [0.30, 0.22, 0.35])[:3]],
        "gripper_open_mm": float(pose_data.get("gripper_open_mm", 68.0)),
        "gripper_grasp_mm": float(pose_data.get("gripper_grasp_mm", 32.0)),
        "updated_at": int(time.time()),
        "operator": operator,
    }
    active_ledger.append_state_change("mesh.scene", "TEACH_OBJECT", record)
    return record


def get_taught_objects(node_id: str, *, ledger: Optional[MeshStateLedger] = None) -> Dict[str, Dict[str, Any]]:
    """Return latest taught scene objects for a node from the signed mesh ledger."""
    active_ledger = ledger or mesh_ledger
    out: Dict[str, Dict[str, Any]] = {}
    for block in active_ledger.read_blocks():
        if block.get("section") != "mesh.scene":
            continue
        payload = block.get("payload")
        if isinstance(payload, dict) and payload.get("node_id") == node_id:
            name = str(payload.get("object_name") or "").strip().lower()
            if name:
                out[name] = payload
    return out


def detect_item_with_ollama_vlm(
    image_bytes: bytes,
    item_label: str,
    *,
    ollama_url: str = "http://127.0.0.1:11434",
    model: str = "gemma4",
    image_size: Tuple[int, int] = (640, 480),
    requester: Optional[Callable[[str, Dict[str, Any]], Dict[str, Any]]] = None,
) -> Dict[str, Any]:
    """Ask local Ollama VLM (e.g. Gemma 4) to locate an object in a webcam frame and return pixel center."""
    b64 = base64.b64encode(image_bytes).decode("ascii")
    prompt = (
        f"Locate '{item_label}' in this image. Reply ONLY with compact JSON: "
        '{"found": true/false, "bbox_norm": [x1, y1, x2, y2], "confidence": 0.0-1.0}.'
    )
    body = {"model": model, "prompt": prompt, "images": [b64], "stream": False, "format": "json"}
    url = f"{ollama_url.rstrip('/')}/api/generate"
    if requester is not None:
        raw = requester(url, body)
    else:
        req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8"), headers={"Content-Type": "application/json"}, method="POST")
        with urllib.request.urlopen(req, timeout=15) as res:
            raw = json.loads(res.read().decode("utf-8"))

    parsed = json.loads(raw.get("response", "{}")) if isinstance(raw.get("response"), str) else (raw if isinstance(raw, dict) else {})
    found = bool(parsed.get("found"))
    bbox = parsed.get("bbox_norm")
    if not found or not isinstance(bbox, list) or len(bbox) != 4:
        return {"found": False, "item": item_label, "confidence": float(parsed.get("confidence", 0.0))}

    w, h = float(image_size[0]), float(image_size[1])
    cx = ((float(bbox[0]) + float(bbox[2])) / 2.0) * w
    cy = ((float(bbox[1]) + float(bbox[3])) / 2.0) * h
    return {
        "found": True,
        "item": item_label,
        "pixel": [round(cx, 1), round(cy, 1)],
        "bbox_norm": [round(float(x), 4) for x in bbox],
        "confidence": round(float(parsed.get("confidence", 0.85)), 3),
    }


def estimate_target_pose(
    node_id: str,
    label: str,
    *,
    observation: Optional[Dict[str, Any]] = None,
    ledger: Optional[MeshStateLedger] = None,
) -> Dict[str, Any]:
    """Fuse direct 3D depth, 2D pixel + hand_eye calibration, and taught scene anchors into a 3D robot pose."""
    obs = observation if isinstance(observation, dict) else {}
    taught = get_taught_objects(node_id, ledger=ledger)
    key = label.strip().lower()
    anchor = taught.get(key)

    # 1. Direct 3D pose from RGB-D / ArUco observation
    direct_xyz = obs.get("item_xyz") or obs.get("target_xyz")
    if isinstance(direct_xyz, (list, tuple)) and len(direct_xyz) >= 3:
        return {
            "source": "rgbd_direct",
            "xyz": (round(float(direct_xyz[0]), 4), round(float(direct_xyz[1]), 4), round(float(direct_xyz[2]), 4)),
            "anchor": anchor,
        }

    # 2. 2D pixel from USB webcam + calibrated hand_eye transform
    pixel = obs.get("pixel") or obs.get("item_pixel")
    cals = get_node_calibrations(node_id, ledger=ledger)
    hand_eye = (cals.get("hand_eye") or {}).get("transform") if isinstance(cals.get("hand_eye"), dict) else None
    if isinstance(pixel, (list, tuple)) and len(pixel) >= 2 and isinstance(hand_eye, dict):
        z_hint = anchor["interior_xyz"][2] if anchor and anchor.get("interior_xyz") else None
        xyz = pixel_to_robot_xyz((float(pixel[0]), float(pixel[1])), hand_eye, z_override_m=z_hint)
        return {"source": "hand_eye_2d", "xyz": xyz, "anchor": anchor}

    # 3. Taught scene anchor fallback
    if anchor and anchor.get("interior_xyz"):
        xyz_raw = anchor["interior_xyz"]
        return {"source": "taught_scene", "xyz": (float(xyz_raw[0]), float(xyz_raw[1]), float(xyz_raw[2])), "anchor": anchor}

    # 4. Safe nominal reach inside standard desktop/arm workspace
    return {"source": "nominal_workspace", "xyz": (0.38, 0.0, 0.36), "anchor": anchor}
