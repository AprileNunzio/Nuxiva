import asyncio

from fastapi import APIRouter, Depends, HTTPException
from fastapi.responses import Response

from access import require_admin

from agenti.cameras import nvr_engine, nvr_store

router = APIRouter()


@router.get("/api/cameras/nvr")
async def overview(_: str = Depends(require_admin)):
    return nvr_engine.overview()


@router.post("/api/cameras/nvr/rescan")
async def rescan(_: str = Depends(require_admin)):
    return {"hardware": nvr_engine.hardware(force=True)}


@router.get("/api/cameras/nvr/{camera}/segments")
async def segments(camera: str, _: str = Depends(require_admin)):
    if not nvr_store.valid(camera):
        raise HTTPException(status_code=400, detail="cam.nvr.invalid")
    return {"segments": nvr_store.segments(camera)}


@router.get("/api/cameras/nvr/{camera}/segments/{segment}")
async def segment(camera: str, segment: str, _: str = Depends(require_admin)):
    if not (nvr_store.valid(camera) and nvr_store.valid(segment)):
        raise HTTPException(status_code=400, detail="cam.nvr.invalid")
    data = await asyncio.to_thread(nvr_store.open_segment, camera, segment)
    if data is None:
        raise HTTPException(status_code=404, detail="cam.nvr.missing")
    return Response(content=data, media_type="video/mp4", headers={"Cache-Control": "no-store", "X-Content-Type-Options": "nosniff"})
