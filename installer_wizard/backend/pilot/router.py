from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from installer_wizard.backend.auth import require_admin

router = APIRouter(prefix="/api/v1/pilot", tags=["pilot"])


class PilotExecuteRequest(BaseModel):
    targetQuery: str = Field(min_length=1, max_length=512)


class PilotStatusResponse(BaseModel):
    state: str
    ownerVerified: bool
    actionsRemaining: int
    piiRedactedCount: int
    activeAppLabel: str


def _native_module():
    try:
        import nuxiva_native
        return nuxiva_native
    except ImportError as exc:
        raise HTTPException(status_code=503, detail="pilot_native_unavailable") from exc


_ENGINE = None


def _get_engine():
    global _ENGINE
    if _ENGINE is None:
        native = _native_module()
        _ENGINE = native.RustPilotEngine(16)
    return _ENGINE


def _snapshot(redacted_count: int = 0) -> PilotStatusResponse:
    engine = _get_engine()
    return PilotStatusResponse(
        state=engine.state(),
        ownerVerified=False,
        actionsRemaining=engine.actions_remaining(),
        piiRedactedCount=redacted_count,
        activeAppLabel="",
    )


@router.get("/status", response_model=PilotStatusResponse)
async def get_pilot_status(_: str = Depends(require_admin)) -> PilotStatusResponse:
    return _snapshot()


@router.post("/kill", response_model=PilotStatusResponse)
async def kill_pilot(_: str = Depends(require_admin)) -> PilotStatusResponse:
    engine = _get_engine()
    engine.halt_by_user()
    return _snapshot()


@router.post("/execute", response_model=PilotStatusResponse)
async def execute_pilot(
    payload: PilotExecuteRequest,
    _: str = Depends(require_admin),
) -> PilotStatusResponse:
    native = _native_module()
    engine = _get_engine()
    _, redacted = native.pilot_scrub_pii(payload.targetQuery)
    try:
        if engine.state() == "idle":
            engine.activate()
        engine.authorize_step("nuxiva.web", "Pilot HUD", False, False, False)
    except ValueError as exc:
        raise HTTPException(status_code=403, detail=str(exc)) from exc
    return _snapshot(redacted_count=redacted)
