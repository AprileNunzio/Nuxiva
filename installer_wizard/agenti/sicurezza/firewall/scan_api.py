import asyncio

from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import JSONResponse

import content_guard
from access import NO_CACHE, require_admin
from state import store as system_store

router = APIRouter()


@router.get("/api/firewall/scan")
async def scan_status(_: str = Depends(require_admin)):
    items = await asyncio.to_thread(content_guard.listing)
    return JSONResponse({"engines": content_guard.engines(), "stats": dict(content_guard.STATS),
                         "quarantine": items[:50]}, headers=NO_CACHE)


@router.delete("/api/firewall/scan/quarantine/{identifier}")
async def scan_release(identifier: str, user: str = Depends(require_admin)):
    removed = await asyncio.to_thread(content_guard.release, identifier)
    if not removed:
        raise HTTPException(404, "Elemento non trovato")
    system_store.event("INFO", f"Quarantena · elemento eliminato (da {user})", "security")
    return JSONResponse({"ok": True}, headers=NO_CACHE)
