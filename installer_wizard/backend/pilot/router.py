import json
import os
import time

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

from installer_wizard.backend.auth import require_admin

router = APIRouter(prefix="/api/v1/pilot", tags=["pilot"])


class PilotExecuteRequest(BaseModel):
    targetQuery: str = Field(min_length=1, max_length=512)


class MacroRecordRequest(BaseModel):
    triggerPhrase: str = Field(min_length=1, max_length=256)
    steps: list[dict] = Field(min_length=1, max_length=32)


class PairingIssueRequest(BaseModel):
    nodeId: str = Field(min_length=1, max_length=128)
    ttlMs: int = Field(default=60000, ge=5000, le=300000)


class PairingVerifyRequest(BaseModel):
    ticketJson: str = Field(min_length=2, max_length=4096)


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
_DISTILLER = None
_PAIRING_SECRET = os.urandom(32)


def _get_engine():
    global _ENGINE
    if _ENGINE is None:
        _ENGINE = _native_module().RustPilotEngine(16)
    return _ENGINE


def _get_distiller():
    global _DISTILLER
    if _DISTILLER is None:
        _DISTILLER = _native_module().RustMacroDistiller(3)
    return _DISTILLER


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
    _get_engine().halt_by_user()
    return _snapshot()


@router.post("/execute", response_model=PilotStatusResponse)
async def execute_pilot(
    payload: PilotExecuteRequest,
    _: str = Depends(require_admin),
) -> PilotStatusResponse:
    native = _native_module()
    engine = _get_engine()
    sanitized, redacted = native.pilot_scrub_pii(payload.targetQuery)
    _get_distiller().match_promoted(sanitized)
    try:
        if engine.state() == "idle":
            engine.activate()
        engine.authorize_step("nuxiva.web", "Pilot HUD", False, False, False)
    except ValueError as exc:
        raise HTTPException(status_code=403, detail=str(exc)) from exc
    return _snapshot(redacted_count=redacted)


@router.post("/macros/record")
async def record_pilot_macro(
    payload: MacroRecordRequest,
    _: str = Depends(require_admin),
) -> dict:
    try:
        encoded = _get_distiller().record_confirmed(
            payload.triggerPhrase,
            json.dumps(payload.steps),
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return json.loads(encoded)


@router.post("/pair/issue")
async def issue_qr_pairing(
    payload: PairingIssueRequest,
    _: str = Depends(require_admin),
) -> dict:
    now_ms = int(time.time() * 1000)
    try:
        encoded = _native_module().pilot_issue_pairing(
            _PAIRING_SECRET,
            payload.nodeId,
            now_ms,
            payload.ttlMs,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return json.loads(encoded)


@router.post("/pair/verify")
async def verify_qr_pairing(
    payload: PairingVerifyRequest,
    _: str = Depends(require_admin),
) -> dict:
    now_ms = int(time.time() * 1000)
    try:
        _native_module().pilot_verify_pairing(_PAIRING_SECRET, payload.ticketJson, now_ms)
    except ValueError as exc:
        raise HTTPException(status_code=403, detail=str(exc)) from exc
    return {"verified": True}
