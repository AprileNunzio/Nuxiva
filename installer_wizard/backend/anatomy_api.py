from __future__ import annotations

import tempfile
from pathlib import Path

from fastapi import APIRouter, Depends, File, HTTPException, Request, UploadFile

from access import require_admin
from anatomy_autofit import apply_autofit, hardware_report
from anatomy_dispatcher import dispatcher
from anatomy_scanner import scanner
from embodiment_safety import safety_guard
from nxpkg import MAX_PACKAGE_BYTES, NxpkgError, install_nxpkg
from state import store

admin_routes = APIRouter()


@admin_routes.get("/api/anatomy/algorithms")
async def admin_anatomy_algorithms(_: str = Depends(require_admin)):
    return scanner.scan()


@admin_routes.post("/api/anatomy/algorithms/rescan")
async def admin_anatomy_rescan(_: str = Depends(require_admin)):
    return scanner.scan()


@admin_routes.put("/api/anatomy/algorithms/select")
async def admin_anatomy_select(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    slot = str(body.get("slot", "")).strip()
    algorithm_id = str(body.get("algorithm_id", "")).strip()
    if not slot:
        raise HTTPException(400, "missing_slot")
    try:
        snapshot = scanner.select_algorithm(slot, algorithm_id)
    except KeyError:
        raise HTTPException(404, "unknown_slot")
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    chosen = algorithm_id or "default"
    store.event("INFO", f"Algoritmo per «{slot}» impostato su «{chosen}» ({user})", "algorithms")
    return snapshot


@admin_routes.put("/api/anatomy/profile")
async def admin_anatomy_profile(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    profile_id = str(body.get("profile", "")).strip()
    clear_overrides = bool(body.get("clear_overrides", False))
    try:
        snapshot = scanner.set_profile(profile_id, clear_overrides=clear_overrides)
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    store.event("INFO", f"Profilo algoritmi impostato su «{profile_id}» ({user})", "algorithms")
    return snapshot


@admin_routes.post("/api/anatomy/algorithms/install")
async def admin_anatomy_install_nxpkg(
    file: UploadFile = File(...),
    user: str = Depends(require_admin),
):
    data = await file.read()
    if not data or len(data) > MAX_PACKAGE_BYTES:
        raise HTTPException(400, "invalid_package_size")
    with tempfile.NamedTemporaryFile(suffix=".nxpkg", delete=False) as tmp:
        tmp.write(data)
        tmp_path = Path(tmp.name)
    try:
        installed = install_nxpkg(tmp_path)
    except NxpkgError as exc:
        raise HTTPException(400, str(exc))
    finally:
        tmp_path.unlink(missing_ok=True)
    store.event("INFO", f"Pacchetto algoritmo «{installed['id']}» ({installed['slot']}) installato da {user}", "algorithms")
    installed.pop("manifest", None)
    return {"installed": installed, "snapshot": scanner.scan()}


@admin_routes.post("/api/anatomy/algorithms/test")
async def admin_anatomy_test(request: Request, _: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    slot = str(body.get("slot", "")).strip()
    algorithm_id = str(body.get("algorithm_id", "")).strip() or None
    if not slot:
        raise HTTPException(400, "missing_slot")
    try:
        return dispatcher.run_conformance(slot, algorithm_id)
    except KeyError:
        raise HTTPException(404, "unknown_slot")
    except ValueError as exc:
        raise HTTPException(400, str(exc))


@admin_routes.post("/api/anatomy/algorithms/dispatch")
async def admin_anatomy_dispatch(request: Request, _: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    slot = str(body.get("slot", "")).strip()
    payload = body.get("payload") if isinstance(body.get("payload"), dict) else {}
    if not slot:
        raise HTTPException(400, "missing_slot")
    try:
        return dispatcher.dispatch(slot, payload)
    except KeyError:
        raise HTTPException(404, "unknown_slot")
    except Exception as exc:
        raise HTTPException(422, str(exc))


@admin_routes.get("/api/anatomy/hardware")
async def admin_anatomy_hardware(_: str = Depends(require_admin)):
    return hardware_report(scanner)


@admin_routes.post("/api/anatomy/autofit")
async def admin_anatomy_autofit(request: Request, user: str = Depends(require_admin)):
    body = await request.json() if (await request.body()) else {}
    clear_overrides = bool(body.get("clear_overrides", False)) if isinstance(body, dict) else False
    res = apply_autofit(scanner, clear_overrides=clear_overrides)
    store.event("INFO", f"Auto-Fit hardware applicato: profilo «{res['applied_profile']}» ({user})", "algorithms")
    return res


@admin_routes.get("/api/anatomy/embodiment")
async def admin_anatomy_embodiment(_: str = Depends(require_admin)):
    return safety_guard.status()


@admin_routes.post("/api/anatomy/estop")
async def admin_anatomy_estop(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    engaged = bool(body.get("engaged", True))
    if engaged:
        state = safety_guard.trigger_estop(str(body.get("reason", "admin_estop")), operator=user)
        store.event("WARN", f"E-Stop attivato da {user}: {state['reason']}", "safety")
    else:
        state = safety_guard.reset_estop(operator=user)
        store.event("INFO", f"E-Stop ripristinato da {user}", "safety")
    return {"estop": state}
