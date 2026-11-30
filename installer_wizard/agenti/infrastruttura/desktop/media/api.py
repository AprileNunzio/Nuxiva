from fastapi import APIRouter, Depends, HTTPException, Request
from fastapi.responses import Response

from access import require_admin, require_display
from agenti.desktop.media import service
from agenti.desktop.media.guard import MediaError
from agenti.desktop.media.vault import vault

public_routes = APIRouter()
admin_routes = APIRouter()
HEADERS = {"Cache-Control": "private, no-store", "X-Content-Type-Options": "nosniff",
           "Content-Security-Policy": "default-src 'none'; sandbox", "Cross-Origin-Resource-Policy": "same-origin",
           "Referrer-Policy": "no-referrer"}
KINDS = {"image", "gallery", "web", "feed"}


@public_routes.get("/api/media/blob/{token}")
async def media_blob(token: str, request: Request):
    require_display(request, "Solo dal display")
    item = vault.get(token)
    if item is None:
        raise HTTPException(404, "Contenuto scaduto")
    return Response(item.data, media_type=item.mime, headers=HEADERS)


@admin_routes.post("/api/media/show")
async def media_show(request: Request, _: str = Depends(require_admin)):
    try:
        payload = await request.json()
    except ValueError:
        raise HTTPException(400, "Richiesta non valida")
    kind = payload.get("kind") if isinstance(payload, dict) else None
    if kind not in KINDS:
        raise HTTPException(400, "Tipo non valido")
    try:
        if kind == "image":
            data = await service.image_card(str(payload.get("url") or ""), str(payload.get("caption") or ""))
        elif kind == "gallery":
            urls = payload.get("urls")
            data = await service.gallery_card(urls if isinstance(urls, list) else [], str(payload.get("caption") or ""))
        elif kind == "feed":
            data = await service.feed_card(str(payload.get("url") or ""))
        else:
            data = await service.web_card(str(payload.get("url") or ""))
    except MediaError as exc:
        raise HTTPException(422, exc.code)
    return {"ok": True, "key": service.show(data)}
