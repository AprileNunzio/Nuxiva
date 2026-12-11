from fastapi import APIRouter, Depends, HTTPException, Request
from fastapi.responses import JSONResponse

from access import NO_CACHE, require_admin
from state import store as system_store

from agenti.firewall import dns_shield as shield

router = APIRouter()


async def body(request: Request) -> dict:
    data = await request.json()
    if not isinstance(data, dict):
        raise HTTPException(400, "Richiesta non valida")
    return data


def fail(exc: shield.DnsError) -> HTTPException:
    return HTTPException(400, str(exc))


@router.get("/api/firewall/dns")
async def dns_status(_: str = Depends(require_admin)):
    return JSONResponse(await shield.status(), headers=NO_CACHE)


@router.put("/api/firewall/dns/config")
async def dns_config(request: Request, user: str = Depends(require_admin)):
    try:
        shield.update_config(await body(request))
    except shield.DnsError as exc:
        raise fail(exc) from None
    system_store.event("INFO", f"Filtro DNS · impostazioni aggiornate (da {user})", "firewall")
    return JSONResponse(await shield.status(), headers=NO_CACHE)


@router.post("/api/firewall/dns/service")
async def dns_service(request: Request, user: str = Depends(require_admin)):
    run = bool((await body(request)).get("run"))
    try:
        await shield.set_service(run)
    except shield.DnsError as exc:
        raise fail(exc) from None
    system_store.event("INFO", f"Filtro DNS · servizio {'acceso' if run else 'spento'} (da {user})", "firewall")
    return JSONResponse(await shield.status(), headers=NO_CACHE)


@router.post("/api/firewall/dns/lists")
async def dns_add_list(request: Request, user: str = Depends(require_admin)):
    data = await body(request)
    try:
        added = await shield.add_list(str(data.get("preset") or ""), str(data.get("url") or ""),
                                      str(data.get("category") or "custom"))
    except shield.DnsError as exc:
        raise fail(exc) from None
    except Exception:
        raise HTTPException(502, "Download dell'elenco non riuscito") from None
    system_store.event("INFO", f"Filtro DNS · elenco {added['id']} aggiornato da {user}", "firewall")
    return JSONResponse({"list": added}, headers=NO_CACHE)


@router.delete("/api/firewall/dns/lists/{identifier}")
async def dns_remove_list(identifier: str, user: str = Depends(require_admin)):
    try:
        shield.remove_list(identifier)
    except shield.DnsError as exc:
        raise fail(exc) from None
    system_store.event("INFO", f"Filtro DNS · elenco {identifier} rimosso da {user}", "firewall")
    return JSONResponse({"ok": True}, headers=NO_CACHE)


@router.post("/api/firewall/dns/test")
async def dns_test(request: Request, _: str = Depends(require_admin)):
    try:
        return JSONResponse(await shield.lookup((await body(request)).get("name", "")), headers=NO_CACHE)
    except shield.DnsError as exc:
        raise fail(exc) from None
