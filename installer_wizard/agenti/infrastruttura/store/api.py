from __future__ import annotations

import hmac
import psutil

import auth
from agenti.store import egress

from access import NO_CACHE, require_admin
from fastapi import APIRouter, Depends, HTTPException, Request
from fastapi.responses import JSONResponse
from agenti.store.catalog import find_item
from agenti.store.repositories import (
    add_repository,
    find_custom_package,
    load_repositories,
    refresh_repository,
    remove_repository,
)
from agenti.store.service import store_service
from agenti.software_hub import catalog as app_catalog, manager as app_manager

admin_routes = APIRouter()


def _verify_origin_and_csrf(request: Request) -> None:
    if request.method in ("POST", "PUT", "DELETE"):
        token = request.headers.get("X-Nuxiva-Request")
        if not token or not hmac.compare_digest(str(token), "1"):
            raise HTTPException(403, "Richiesta non valida")
        origin = request.headers.get("origin")
        if origin:
            host = request.headers.get("host", "")
            if origin.split("://", 1)[-1].rstrip("/") != host:
                raise HTTPException(403, "Origine non autorizzata")


@admin_routes.get("/api/store/packages")
async def list_store_packages() -> JSONResponse:
    catalog = store_service.list_all()
    repos = load_repositories()
    disk_free_gb = round(psutil.disk_usage("/").free / (1024**3), 1)
    ram_total_gb = round(psutil.virtual_memory().total / (1024**3), 1)
    return JSONResponse(
        {
            "packages": catalog,
            "repositories": repos,
            "resources": {
                "disk_free_gb": disk_free_gb,
                "ram_total_gb": ram_total_gb,
            },
        },
        headers=NO_CACHE,
    )


@admin_routes.get("/api/store/repositories")
async def list_store_repositories() -> JSONResponse:
    repos = load_repositories()
    return JSONResponse({"repositories": repos}, headers=NO_CACHE)


@admin_routes.post("/api/store/repositories")
async def create_store_repository(
    request: Request,
    _: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    try:
        body = await request.json()
        if not isinstance(body, dict):
            raise ValueError("Corpo richiesta non valido.")
    except Exception as exc:
        raise HTTPException(400, str(exc))

    name = str(body.get("name", "")).strip()
    url = str(body.get("url", "")).strip()
    description = str(body.get("description", "")).strip()
    packages = body.get("packages")

    try:
        new_repo = add_repository(name=name, url=url, description=description, packages=packages)
        return JSONResponse({"ok": True, "repository": new_repo}, status_code=201, headers=NO_CACHE)
    except ValueError as val_err:
        raise HTTPException(400, str(val_err))


@admin_routes.post("/api/store/repositories/{repo_id}/refresh")
async def refresh_store_repository(
    repo_id: str,
    _: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    try:
        repo = await refresh_repository(repo_id)
    except ValueError as err:
        raise HTTPException(400, str(err))
    safe = {k: v for k, v in repo.items() if k != "packages"}
    return JSONResponse({"ok": True, "repository": safe}, headers=NO_CACHE)


@admin_routes.get("/api/egress")
async def list_egress_owners(_: str = Depends(require_admin)) -> JSONResponse:
    return JSONResponse({"owners": egress.declared_owners()}, headers=NO_CACHE)


@admin_routes.put("/api/egress")
async def set_egress_approval(
    request: Request,
    user: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "invalid_body")
    if not auth.authenticate(user, str(body.get("password", "")), request.client.host if request.client else ""):
        raise HTTPException(403, "reauthentication_failed")
    owner = str(body.get("owner", ""))
    declared = egress.declared_owners().get(owner)
    if declared is None:
        raise HTTPException(404, "owner_not_found")
    try:
        approved = egress.set_approved(owner, declared["declared"], body.get("hosts", []))
    except ValueError as err:
        raise HTTPException(400, str(err))
    return JSONResponse({"owner": owner, "declared": declared["declared"], "approved": approved}, headers=NO_CACHE)


@admin_routes.delete("/api/store/repositories/{repo_id}")
async def delete_store_repository(
    repo_id: str,
    _: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    try:
        removed = remove_repository(repo_id)
        if not removed:
            raise HTTPException(404, "Repository non trovato.")
        return JSONResponse({"ok": True, "id": repo_id}, headers=NO_CACHE)
    except ValueError as val_err:
        raise HTTPException(400, str(val_err))


@admin_routes.get("/api/store/packages/{item_id}")
async def get_store_package(item_id: str) -> JSONResponse:
    item = find_item(item_id)
    if not item:
        custom_pkg = find_custom_package(item_id)
        if not custom_pkg:
            raise HTTPException(404, "Pacchetto non trovato")
        budget_ok, reason = store_service.verify_resource_budget(item_id)
        return JSONResponse(
            {
                "id": custom_pkg["id"],
                "title": custom_pkg["title"],
                "description": custom_pkg["description"],
                "size_gb": custom_pkg["size_gb"],
                "category": custom_pkg["category"],
                "removable": True,
                "source": "custom",
                "repository_id": custom_pkg.get("repository_id"),
                "repository_name": custom_pkg.get("repository_name"),
                "budget_ok": budget_ok,
                "budget_reason": reason,
            },
            headers=NO_CACHE,
        )
    budget_ok, reason = store_service.verify_resource_budget(item_id)
    return JSONResponse(
        {
            "id": item.id,
            "title": item.title,
            "description": item.description,
            "size_gb": item.size_gb,
            "category": item.category,
            "removable": item.removable,
            "source": "official",
            "repository_id": "official",
            "repository_name": "Repository Ufficiale Nuxiva",
            "budget_ok": budget_ok,
            "budget_reason": reason,
        },
        headers=NO_CACHE,
    )


@admin_routes.post("/api/store/packages/{item_id}/install")
async def install_store_package(
    item_id: str,
    request: Request,
    user: str = Depends(require_admin),
    _: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    force = False
    accept_risk = False
    try:
        body = await request.json()
        if isinstance(body, dict):
            force = bool(body.get("force", False))
            accept_risk = body.get("accept_risk") is True
    except Exception:
        pass
    if not force:
        force = request.query_params.get("force") == "1"

    res = await store_service.install_package(item_id, user, force=force, accept_risk=accept_risk)
    if res.get("advisory"):
        return JSONResponse(res, status_code=200, headers=NO_CACHE)
    if not res.get("ok"):
        raise HTTPException(400, res.get("error", "install_failed"))
    return JSONResponse(res, headers=NO_CACHE)


@admin_routes.post("/api/store/packages/{item_id}/uninstall")
async def uninstall_store_package(
    item_id: str,
    request: Request,
    user: str = Depends(require_admin),
    _: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    res = await store_service.uninstall_package(item_id, user)
    if not res.get("ok"):
        raise HTTPException(400, res.get("error", "uninstall_failed"))
    return JSONResponse(res, headers=NO_CACHE)


@admin_routes.get("/api/store/apps")
async def list_store_apps(query: str = "", category: str = "", state: str = "", limit: int = 60, offset: int = 0) -> JSONResponse:
    if state not in ("", "installed", "available", "installing", "removing"):
        raise HTTPException(400, "Stato non valido")
    data = app_manager.listing(query, category, state, limit, offset)
    disk_free_gb = round(psutil.disk_usage("/").free / (1024**3), 1)
    return JSONResponse({**data, "disk_free_gb": disk_free_gb}, headers=NO_CACHE)


@admin_routes.get("/api/store/apps/history")
async def store_apps_history(_: str = Depends(require_admin)) -> JSONResponse:
    return JSONResponse({"intact": app_manager.verify_history(), "entries": app_manager.history(50)}, headers=NO_CACHE)


@admin_routes.get("/api/store/apps/{app_id}")
async def get_store_app(app_id: str) -> JSONResponse:
    try:
        return JSONResponse(app_manager.describe(app_id), headers=NO_CACHE)
    except app_catalog.CatalogError:
        raise HTTPException(404, "Programma non trovato")


async def _app_job(op: str, app_id: str, request: Request) -> JSONResponse:
    approved = False
    try:
        body = await request.json()
        approved = isinstance(body, dict) and body.get("approved") is True
    except Exception:
        pass
    try:
        res = app_manager.start(op, app_id, "store", approved)
    except app_catalog.CatalogError:
        raise HTTPException(404, "Programma non trovato")
    if res["status"] in ("blocked", "needs_confirmation"):
        return JSONResponse(res, status_code=200 if res["status"] == "needs_confirmation" else 400, headers=NO_CACHE)
    return JSONResponse(res, status_code=202, headers=NO_CACHE)


@admin_routes.post("/api/store/apps/{app_id}/install")
async def install_store_app(
    app_id: str,
    request: Request,
    _: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    return await _app_job("install", app_id, request)


@admin_routes.post("/api/store/apps/{app_id}/uninstall")
async def uninstall_store_app(
    app_id: str,
    request: Request,
    _: str = Depends(require_admin),
    __: None = Depends(_verify_origin_and_csrf),
) -> JSONResponse:
    return await _app_job("remove", app_id, request)
