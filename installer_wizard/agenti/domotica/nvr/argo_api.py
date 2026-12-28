import asyncio

from fastapi import APIRouter, Depends, HTTPException, Request

from access import require_admin

from agenti.nvr import argo

routes = APIRouter()


def _fail(exc: argo.ArgoError):
    raise HTTPException(exc.status, exc.code)


@routes.get("/api/nvr/v2/status")
async def argo_status(_: str = Depends(require_admin)):
    return {**argo.status(), "installed": argo.available()}


@routes.get("/api/nvr/v2/settings")
async def argo_settings(_: str = Depends(require_admin)):
    try:
        return await asyncio.to_thread(argo.get_settings)
    except argo.ArgoError as exc:
        _fail(exc)


@routes.put("/api/nvr/v2/settings")
async def argo_settings_set(request: Request, _: str = Depends(require_admin)):
    if int(request.headers.get("content-length") or 0) > argo.MAX_BODY:
        raise HTTPException(413, "nvr.error.too_large")
    try:
        body = await request.json()
    except ValueError:
        raise HTTPException(400, "nvr.settings.invalid")
    try:
        return await asyncio.to_thread(argo.set_settings, body)
    except argo.ArgoError as exc:
        _fail(exc)


@routes.get("/api/nvr/v2/events")
async def argo_events(limit: int = 50, _: str = Depends(require_admin)):
    try:
        return {"events": await asyncio.to_thread(argo.list_events, limit)}
    except argo.ArgoError as exc:
        _fail(exc)


@routes.post("/api/nvr/v2/search")
async def argo_search(request: Request, _: str = Depends(require_admin)):
    if int(request.headers.get("content-length") or 0) > argo.MAX_BODY:
        raise HTTPException(413, "nvr.error.too_large")
    try:
        body = await request.json()
    except ValueError:
        raise HTTPException(400, "nvr.search.invalid")
    if not isinstance(body, dict):
        raise HTTPException(400, "nvr.search.invalid")
    try:
        hits = await asyncio.to_thread(argo.search, body.get("text"), body.get("limit", 50), body.get("offset_min", 0))
        return {"hits": hits}
    except (argo.ArgoError, ValueError, TypeError) as exc:
        if isinstance(exc, argo.ArgoError):
            _fail(exc)
        raise HTTPException(400, "nvr.search.invalid")
