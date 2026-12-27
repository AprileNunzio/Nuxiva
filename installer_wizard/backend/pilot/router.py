import json
import os
import time

from fastapi import APIRouter, Depends, HTTPException
from pydantic import BaseModel, Field

try:
    from access import require_admin
except ImportError:
    from installer_wizard.backend.access import require_admin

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


class ProactivityEventRequest(BaseModel):
    source: str = Field(min_length=1, max_length=128)
    summary: str = Field(min_length=1, max_length=512)
    urgency: str = Field(default="normal")
    relevanceScore: int = Field(default=70, ge=0, le=100)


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
_LEDGER = None
_ARBITER = None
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


def _get_ledger():
    global _LEDGER
    if _LEDGER is None:
        _LEDGER = _native_module().RustAuditLedger()
    return _LEDGER


def _get_arbiter():
    global _ARBITER
    if _ARBITER is None:
        _ARBITER = _native_module().RustProactivityArbiter(60, 30000)
    return _ARBITER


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
async def kill_pilot(user: str = Depends(require_admin)) -> PilotStatusResponse:
    _get_engine().halt_by_user()
    _get_ledger().append(user, "pilot.halt_by_user", int(time.time() * 1000))
    return _snapshot()


@router.post("/execute", response_model=PilotStatusResponse)
async def execute_pilot(
    payload: PilotExecuteRequest,
    user: str = Depends(require_admin),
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
    _get_ledger().append(user, f"pilot.execute:{sanitized}", int(time.time() * 1000))
    return _snapshot(redacted_count=redacted)


@router.post("/macros/record")
async def record_pilot_macro(
    payload: MacroRecordRequest,
    user: str = Depends(require_admin),
) -> dict:
    try:
        encoded = _get_distiller().record_confirmed(
            payload.triggerPhrase,
            json.dumps(payload.steps),
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    _get_ledger().append(user, f"pilot.macro.record:{payload.triggerPhrase}", int(time.time() * 1000))
    return json.loads(encoded)


@router.post("/pair/issue")
async def issue_qr_pairing(
    payload: PairingIssueRequest,
    user: str = Depends(require_admin),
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
    _get_ledger().append(user, f"pilot.pair.issue:{payload.nodeId}", now_ms)
    return json.loads(encoded)


@router.post("/pair/verify")
async def verify_qr_pairing(
    payload: PairingVerifyRequest,
    user: str = Depends(require_admin),
) -> dict:
    now_ms = int(time.time() * 1000)
    try:
        _native_module().pilot_verify_pairing(_PAIRING_SECRET, payload.ticketJson, now_ms)
    except ValueError as exc:
        raise HTTPException(status_code=403, detail=str(exc)) from exc
    _get_ledger().append(user, "pilot.pair.verify", now_ms)
    return {"verified": True}


@router.get("/audit")
async def get_pilot_audit(_: str = Depends(require_admin)) -> dict:
    ledger = _get_ledger()
    return {
        "valid": ledger.verify_chain(),
        "entries": json.loads(ledger.entries_json()),
    }


@router.post("/proactivity/evaluate")
async def evaluate_proactivity(
    payload: ProactivityEventRequest,
    _: str = Depends(require_admin),
) -> dict:
    now_ms = int(time.time() * 1000)
    try:
        decision = _get_arbiter().evaluate(
            payload.source,
            payload.summary,
            payload.urgency,
            payload.relevanceScore,
            now_ms,
        )
    except ValueError as exc:
        raise HTTPException(status_code=400, detail=str(exc)) from exc
    return {"decision": decision}
