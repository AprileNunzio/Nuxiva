from __future__ import annotations

import tempfile
from pathlib import Path

from fastapi import APIRouter, Depends, File, Form, HTTPException, Request, UploadFile

import auth
from access import require_admin
from anatomy_autofit import apply_autofit, hardware_report
from anatomy_dispatcher import dispatcher, invalidate_hosts
from anatomy_scanner import scanner
from embodiment_safety import safety_guard
from mesh_provisioner import ScopeEscalationError, list_device_plans, mesh_ledger, plan_installation
from agenti.store.egress import approved_hosts, set_approved
from nxpkg import MAX_PACKAGE_BYTES, NxpkgError, install_nxpkg, rollback_nxpkg, validate_permissions
from provider_config import provider_secrets
from nxpkg_trust import add_signer, list_signers, remove_signer, trusted_public_pems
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
    mesh_ledger.append_state_change("algorithms", "SELECT_ALGORITHM", {"slot": slot, "algorithm_id": chosen, "user": user})
    store.event("INFO", f"Algoritmo per «{slot}» impostato su «{chosen}» ({user})", "algorithms")
    return snapshot


@admin_routes.put("/api/anatomy/algorithms/chain")
async def admin_anatomy_chain(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    slot = str(body.get("slot", "")).strip()
    fallbacks = body.get("fallbacks", [])
    if not slot:
        raise HTTPException(400, "missing_slot")
    try:
        snapshot = scanner.set_chain(slot, fallbacks)
    except KeyError:
        raise HTTPException(404, "unknown_slot")
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    mesh_ledger.append_state_change("algorithms", "SET_FALLBACK_CHAIN", {"slot": slot, "fallbacks": fallbacks, "user": user})
    store.event("INFO", f"Catena di fallback per «{slot}» aggiornata ({user})", "algorithms")
    return snapshot


def _find_algorithm(slot: str, algorithm_id: str) -> dict:
    snapshot = scanner.scan()
    slot_obj = next((s for s in snapshot["slots"] if s["slot"] == slot), None)
    if slot_obj is None:
        raise HTTPException(404, "unknown_slot")
    algo = next((a for a in slot_obj["algorithms"] if a["id"] == algorithm_id), None)
    if algo is None:
        raise HTTPException(404, "unknown_algorithm")
    return algo


def _declared_hosts(algo: dict) -> list[str]:
    try:
        perms = validate_permissions(algo["slot"], algo.get("permissions"))
    except NxpkgError:
        return []
    return perms["hosts"] if perms["network"] else []


@admin_routes.get("/api/anatomy/providers")
async def admin_anatomy_providers(_: str = Depends(require_admin)):
    snapshot = scanner.scan()
    secrets_set = {}
    network = {}
    for slot_obj in snapshot["slots"]:
        for algo in slot_obj["algorithms"]:
            owner = f"{slot_obj['slot']}/{algo['id']}"
            if algo["config"]["secrets"]:
                secrets_set[owner] = provider_secrets.names_set(slot_obj["slot"], algo["id"])
            declared = _declared_hosts(algo)
            if declared:
                network[owner] = {"declared": declared, "approved": approved_hosts(owner, declared)}
    return {"snapshot": snapshot, "secrets_set": secrets_set, "network": network}


@admin_routes.put("/api/anatomy/providers/network")
async def admin_anatomy_provider_network(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    _reauthenticate(request, user, str(body.get("password", "")))
    slot = str(body.get("slot", "")).strip()
    algorithm_id = str(body.get("algorithm_id", "")).strip()
    algo = _find_algorithm(slot, algorithm_id)
    declared = _declared_hosts(algo)
    owner = f"{slot}/{algorithm_id}"
    try:
        approved = set_approved(owner, declared, body.get("hosts", []))
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    invalidate_hosts(owner)
    mesh_ledger.append_state_change("algorithms", "SET_PROVIDER_NETWORK", {"slot": slot, "algorithm_id": algorithm_id, "hosts": approved, "user": user})
    return {"declared": declared, "approved": approved}


@admin_routes.put("/api/anatomy/providers/params")
async def admin_anatomy_provider_params(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    slot = str(body.get("slot", "")).strip()
    algorithm_id = str(body.get("algorithm_id", "")).strip()
    _find_algorithm(slot, algorithm_id)
    try:
        snapshot = scanner.set_params(slot, algorithm_id, body.get("params", {}))
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    mesh_ledger.append_state_change("algorithms", "SET_PROVIDER_PARAMS", {"slot": slot, "algorithm_id": algorithm_id, "names": sorted((body.get("params") or {}).keys()), "user": user})
    return snapshot


@admin_routes.put("/api/anatomy/providers/secret")
async def admin_anatomy_provider_secret(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    _reauthenticate(request, user, str(body.get("password", "")))
    slot = str(body.get("slot", "")).strip()
    algorithm_id = str(body.get("algorithm_id", "")).strip()
    name = str(body.get("name", "")).strip()
    algo = _find_algorithm(slot, algorithm_id)
    try:
        if body.get("delete") is True:
            if not provider_secrets.delete(slot, algorithm_id, name):
                raise HTTPException(404, "secret_not_set")
            action = "DELETE_PROVIDER_SECRET"
        else:
            provider_secrets.set(slot, algorithm_id, algo["config"]["secrets"], name, str(body.get("value", "")))
            action = "SET_PROVIDER_SECRET"
    except ValueError as exc:
        raise HTTPException(400, str(exc))
    mesh_ledger.append_state_change("algorithms", action, {"slot": slot, "algorithm_id": algorithm_id, "name": name, "user": user})
    return {"secrets_set": provider_secrets.names_set(slot, algorithm_id)}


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
    mesh_ledger.append_state_change("algorithms", "SET_PROFILE", {"profile": profile_id, "clear_overrides": clear_overrides, "user": user})
    store.event("INFO", f"Profilo algoritmi impostato su «{profile_id}» ({user})", "algorithms")
    return snapshot


UNTRUSTED_CONFIRMATION = "INSTALL UNTRUSTED"


def _reauthenticate(request: Request, user: str, password: str) -> None:
    ip = request.client.host if request.client else ""
    if not auth.authenticate(user, password, ip):
        raise HTTPException(403, "reauthentication_failed")


@admin_routes.post("/api/anatomy/algorithms/install")
async def admin_anatomy_install_nxpkg(
    request: Request,
    file: UploadFile = File(...),
    password: str = Form(...),
    allow_untrusted: str = Form(""),
    allow_downgrade: str = Form(""),
    user: str = Depends(require_admin),
):
    _reauthenticate(request, user, password)
    data = await file.read(MAX_PACKAGE_BYTES + 1)
    if not data or len(data) > MAX_PACKAGE_BYTES:
        raise HTTPException(400, "invalid_package_size")
    untrusted = allow_untrusted == UNTRUSTED_CONFIRMATION
    if allow_untrusted and not untrusted:
        raise HTTPException(400, "invalid_untrusted_confirmation")
    with tempfile.NamedTemporaryFile(suffix=".nxpkg", delete=False) as tmp:
        tmp.write(data)
        tmp_path = Path(tmp.name)
    try:
        installed = install_nxpkg(
            tmp_path,
            trusted_public_pems=None if untrusted else trusted_public_pems(),
            require_signature=not untrusted,
            allow_downgrade=allow_downgrade == "1",
        )
    except NxpkgError as exc:
        raise HTTPException(400, str(exc))
    finally:
        tmp_path.unlink(missing_ok=True)
    mesh_ledger.append_state_change(
        "store.nxpkg",
        "INSTALL_NXPKG",
        {
            "id": installed["id"],
            "slot": installed["slot"],
            "version": installed["version"],
            "previous_version": installed["previous_version"],
            "fingerprint": installed["fingerprint"],
            "trusted": installed["trusted"],
            "untrusted_override": untrusted,
            "user": user,
        },
    )
    store.event("INFO", f"Pacchetto algoritmo «{installed['id']}» ({installed['slot']}) installato da {user}", "algorithms")
    installed.pop("manifest", None)
    return {"installed": installed, "snapshot": scanner.scan()}


@admin_routes.post("/api/anatomy/algorithms/rollback")
async def admin_anatomy_rollback(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    _reauthenticate(request, user, str(body.get("password", "")))
    try:
        restored = rollback_nxpkg(str(body.get("slot", "")).strip(), str(body.get("algorithm_id", "")).strip())
    except NxpkgError as exc:
        raise HTTPException(400, str(exc))
    mesh_ledger.append_state_change("store.nxpkg", "ROLLBACK_NXPKG", {**restored, "user": user})
    store.event("INFO", f"Pacchetto algoritmo «{restored['id']}» ripristinato alla versione precedente da {user}", "algorithms")
    return {"restored": restored, "snapshot": scanner.scan()}


@admin_routes.get("/api/anatomy/signers")
async def admin_anatomy_signers(_: str = Depends(require_admin)):
    return {"signers": [{"fingerprint": row["fingerprint"], "level": row["level"]} for row in list_signers()]}


@admin_routes.post("/api/anatomy/signers")
async def admin_anatomy_add_signer(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    _reauthenticate(request, user, str(body.get("password", "")))
    try:
        added = add_signer(str(body.get("public_key_pem", "")).encode("utf-8"))
    except NxpkgError as exc:
        raise HTTPException(400, str(exc))
    mesh_ledger.append_state_change("store.nxpkg", "TRUST_SIGNER", {"fingerprint": added["fingerprint"], "user": user})
    return added


@admin_routes.delete("/api/anatomy/signers/{fingerprint}")
async def admin_anatomy_remove_signer(fingerprint: str, request: Request, user: str = Depends(require_admin)):
    _reauthenticate(request, user, request.headers.get("X-Nuxiva-Password", ""))
    try:
        removed = remove_signer(fingerprint)
    except NxpkgError as exc:
        raise HTTPException(400, str(exc))
    if not removed:
        raise HTTPException(404, "signer_not_found")
    mesh_ledger.append_state_change("store.nxpkg", "UNTRUST_SIGNER", {"fingerprint": fingerprint, "user": user})
    return {"removed": fingerprint}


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
    mesh_ledger.append_state_change("algorithms", "AUTOFIT_PROFILE", {"profile": res["applied_profile"], "user": user})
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
    mesh_ledger.append_state_change("safety.estop", "SET_ESTOP", {"engaged": engaged, "reason": state.get("reason", ""), "user": user})
    return {"estop": state}


@admin_routes.get("/api/anatomy/mesh/plans")
async def admin_mesh_plans(_: str = Depends(require_admin)):
    return {"plans": list_device_plans()}


@admin_routes.get("/api/anatomy/mesh/plan/{embodiment_id}")
async def admin_mesh_plan(embodiment_id: str, _: str = Depends(require_admin)):
    try:
        return plan_installation(embodiment_id)
    except KeyError:
        raise HTTPException(404, "unknown_embodiment")
    except ScopeEscalationError as exc:
        raise HTTPException(400, str(exc))


@admin_routes.get("/api/anatomy/mesh/ledger")
async def admin_mesh_ledger(_: str = Depends(require_admin)):
    return mesh_ledger.status()


@admin_routes.post("/api/anatomy/mesh/nodes/enroll")
async def admin_mesh_enroll(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    node_id = str(body.get("node_id", "")).strip()
    embodiment_id = str(body.get("embodiment_id", "")).strip()
    pub_fp = str(body.get("public_key_fp", "")).strip()
    if not node_id or not embodiment_id:
        raise HTTPException(400, "missing_node_or_embodiment")
    try:
        block = mesh_ledger.enroll_node(
            node_id,
            embodiment_id,
            pub_fp,
            display_name=str(body.get("display_name", "")),
            aliases=body.get("aliases") if isinstance(body.get("aliases"), list) else None,
            room=str(body.get("room", "")),
            nearby_objects=body.get("nearby_objects") if isinstance(body.get("nearby_objects"), list) else None,
        )
    except (KeyError, ScopeEscalationError) as exc:
        raise HTTPException(400, str(exc))
    store.event("INFO", f"Nodo mesh «{node_id}» ({embodiment_id}) arruolato da {user}", "mesh")
    return {"block": block, "ledger": mesh_ledger.status()}


@admin_routes.get("/api/anatomy/mesh/nodes/resolve")
async def admin_mesh_resolve(q: str, scope: str | None = None, _: str = Depends(require_admin)):
    try:
        node = mesh_ledger.resolve_node(q, required_scope=scope)
    except ScopeEscalationError as exc:
        raise HTTPException(403, str(exc))
    if node is None:
        raise HTTPException(404, "node_not_found")
    return {"node": node}


@admin_routes.post("/api/anatomy/robot/dispatch_task")
async def admin_robot_dispatch_task(request: Request, user: str = Depends(require_admin)):
    from embodiment_safety import SafetyViolation
    from robot_orchestrator import RobotTaskError, dispatch_robot_task

    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    target = str(body.get("target", "")).strip()
    action = str(body.get("action", "fetch_item")).strip()
    if not target:
        raise HTTPException(400, "missing_target")
    try:
        return dispatch_robot_task(
            target,
            action,
            item=str(body.get("item", "")),
            source=str(body.get("source", "")),
            vision_observations=body.get("vision_observations"),
            operator=user,
        )
    except ScopeEscalationError as exc:
        raise HTTPException(403, str(exc))
    except SafetyViolation as exc:
        raise HTTPException(409, str(exc))
    except RobotTaskError as exc:
        raise HTTPException(404, str(exc))


@admin_routes.post("/api/anatomy/mesh/nodes/revoke")
async def admin_mesh_revoke(request: Request, user: str = Depends(require_admin)):
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    node_id = str(body.get("node_id", "")).strip()
    reason = str(body.get("reason", "admin_revoke")).strip()
    if not node_id:
        raise HTTPException(400, "missing_node_id")
    block = mesh_ledger.revoke_node(node_id, reason)
    store.event("WARN", f"Nodo mesh «{node_id}» revocato da {user}: {reason}", "mesh")
    return {"block": block, "ledger": mesh_ledger.status()}
