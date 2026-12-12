from fastapi import APIRouter, Depends

from access import require_admin

from agenti.cameras import nvr_engine

router = APIRouter()


@router.get("/api/cameras/nvr")
async def overview(_: str = Depends(require_admin)):
    return nvr_engine.overview()


@router.post("/api/cameras/nvr/rescan")
async def rescan(_: str = Depends(require_admin)):
    return {"hardware": nvr_engine.hardware(force=True)}
