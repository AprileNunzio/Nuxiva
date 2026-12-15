from __future__ import annotations

from fastapi import APIRouter, Depends, HTTPException, Request

from access import require_admin
from brain_mesh_context import build_mesh_brain_context
from embodiment_safety import SafetyViolation
from mesh_sync import MeshSyncError, MeshSyncStore
from node_calibration import CalibrationError, get_node_calibrations, run_node_calibration
from node_hardware import BOARD_RULES, HardwareConfigError, get_node_hardware, save_node_hardware
from node_peripherals import save_peripheral_config, scan_node_peripherals
from node_vitals import scan_node_vitals
from peripheral_runtime import PeripheralRuntimeError, apply_peripheral_runtime
from state import store

admin_routes = APIRouter()
_sync_store = MeshSyncStore()


@admin_routes.get("/api/v5/mesh/nodes/{node_id}/vitals")
async def admin_get_node_vitals(node_id: str, _: str = Depends(require_admin)):
    remote = _sync_store.get_remote_vitals(node_id)
    if remote is not None:
        return {**remote, "node_id": node_id, "remote": True}
    return {**scan_node_vitals(), "node_id": node_id, "remote": False}


@admin_routes.get("/api/v5/mesh/nodes/{node_id}/peripherals")
async def admin_get_node_peripherals(node_id: str, _: str = Depends(require_admin)):
    remote = _sync_store.get_remote_peripherals(node_id)
    if remote is not None:
        return remote
    return scan_node_peripherals(node_id)


@admin_routes.put("/api/v5/mesh/nodes/{node_id}/peripherals/{peripheral_id}/config")
async def admin_put_node_peripheral_config(
    node_id: str,
    peripheral_id: str,
    request: Request,
    user: str = Depends(require_admin),
):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    kind = str(body.get("kind", "")).strip()
    values = body.get("values") if isinstance(body.get("values"), dict) else {}
    device_path = str(body.get("device_path", "")).strip()
    res = save_peripheral_config(node_id, peripheral_id, kind, values, operator=user)
    if _sync_store.get_remote_peripherals(node_id) is not None:
        queued = _sync_store.enqueue_remote_config(node_id, peripheral_id, kind, values, operator=user)
        runtime_res = {"applied": False, "queued_for_remote": True, "queued": queued}
    else:
        try:
            runtime_res = apply_peripheral_runtime(peripheral_id, kind, values, device_path=device_path)
        except PeripheralRuntimeError as exc:
            raise HTTPException(400, str(exc))
    store.event("INFO", f"Periferica «{peripheral_id}» sul nodo «{node_id}» configurata da {user}", "mesh")
    scan = _sync_store.get_remote_peripherals(node_id) or scan_node_peripherals(node_id)
    return {**res, "runtime": runtime_res, "scan": scan}


@admin_routes.post("/api/v5/mesh/sync/heartbeat")
async def admin_mesh_sync_heartbeat(request: Request, _: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict) or not isinstance(body.get("envelope"), dict):
        raise HTTPException(400, "invalid_body")
    key_hex = str(body.get("verify_key_hex", "")).strip()
    try:
        verify_key = bytes.fromhex(key_hex)
    except ValueError:
        raise HTTPException(400, "invalid_verify_key_hex")
    try:
        return _sync_store.ingest_heartbeat(body["envelope"], verify_key)
    except MeshSyncError as exc:
        raise HTTPException(401, str(exc))


@admin_routes.get("/api/v5/mesh/nodes/{node_id}/hardware")
async def admin_get_node_hardware(node_id: str, _: str = Depends(require_admin)):
    return {
        "hardware": get_node_hardware(node_id),
        "calibrations": get_node_calibrations(node_id),
        "boards": {k: {"reserved": sorted(v["reserved"]), "input_only": sorted(v["input_only"])} for k, v in BOARD_RULES.items()},
    }


@admin_routes.put("/api/v5/mesh/nodes/{node_id}/hardware")
async def admin_put_node_hardware(node_id: str, request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    try:
        res = save_node_hardware(node_id, body, operator=user)
    except HardwareConfigError as exc:
        raise HTTPException(400, str(exc))
    store.event("INFO", f"Configurazione hardware/ruolo del nodo «{node_id}» salvata da {user}", "mesh")
    return {**res, "calibrations": get_node_calibrations(node_id)}


@admin_routes.post("/api/v5/mesh/nodes/{node_id}/calibrate")
async def admin_calibrate_node(node_id: str, request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    mode = str(body.get("mode", "")).strip()
    params = body.get("params") if isinstance(body.get("params"), dict) else {}
    try:
        res = run_node_calibration(node_id, mode, params=params, operator=user)
    except SafetyViolation as exc:
        raise HTTPException(409, str(exc))
    except CalibrationError as exc:
        raise HTTPException(400, str(exc))
    store.event("INFO", f"Autocalibrazione «{mode}» completata per «{node_id}» ({user})", "mesh")
    return {**res, "calibrations": get_node_calibrations(node_id)}


@admin_routes.get("/api/v5/mesh/brain/context")
async def admin_brain_mesh_context(_: str = Depends(require_admin)):
    return build_mesh_brain_context()


@admin_routes.get("/api/v5/mesh/bootstrap/{embodiment_id}")
async def admin_mesh_bootstrap(embodiment_id: str, _: str = Depends(require_admin)):
    from pathlib import Path
    import tomllib

    safe_id = embodiment_id.strip().lower()
    if not safe_id.replace("_", "").isalnum():
        raise HTTPException(400, "invalid_embodiment_id")
    manifest = Path(__file__).resolve().parents[2] / "embodiment" / safe_id / "embodiment.toml"
    if not manifest.exists():
        raise HTTPException(404, f"embodiment_not_found:{safe_id}")
    data = tomllib.loads(manifest.read_text(encoding="utf-8"))
    return {
        "embodiment_id": safe_id,
        "manifest": data,
        "sync_endpoint": "/api/v5/mesh/sync/heartbeat",
        "heartbeat_interval_s": 30,
    }


@admin_routes.get("/api/v5/mesh/nodes/{node_id}/scene")
async def admin_get_node_scene(node_id: str, _: str = Depends(require_admin)):
    from robot_driver_registry import SUPPORTED_DRIVERS
    from robot_vision_pose import get_taught_objects

    return {"node_id": node_id, "objects": get_taught_objects(node_id), "supported_drivers": list(SUPPORTED_DRIVERS)}


@admin_routes.put("/api/v5/mesh/nodes/{node_id}/scene/{object_name}")
async def admin_teach_node_object(node_id: str, object_name: str, request: Request, user: str = Depends(require_admin)):
    from robot_vision_pose import get_taught_objects, save_taught_object

    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    try:
        saved = save_taught_object(node_id, object_name, body, operator=user)
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    store.event("INFO", f"Oggetto fisico «{object_name}» insegnato al nodo «{node_id}» da {user}", "mesh")
    return {"ok": True, "object": saved, "objects": get_taught_objects(node_id)}


@admin_routes.post("/api/v5/mesh/nodes/{node_id}/execute")
async def admin_execute_robot_task(node_id: str, request: Request, user: str = Depends(require_admin)):
    from robot_orchestrator import RobotTaskError, dispatch_robot_task

    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    action = str(body.get("action") or "fetch_item").strip()
    item = str(body.get("item") or "").strip()
    source = str(body.get("source") or "").strip()
    obs = dict(body.get("vision_observations") or {}) if isinstance(body.get("vision_observations"), dict) else {}
    obs["dry_run"] = bool(body.get("dry_run", True))
    if "speed_pct" in body:
        obs["speed_pct"] = int(body["speed_pct"])
    try:
        return dispatch_robot_task(node_id, action, item=item, source=source, vision_observations=obs, operator=user)
    except SafetyViolation as exc:
        raise HTTPException(409, str(exc))
    except RobotTaskError as exc:
        raise HTTPException(404, str(exc))

