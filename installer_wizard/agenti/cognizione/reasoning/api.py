import json
from typing import Literal

from fastapi import APIRouter, Depends, HTTPException, Query
from fastapi.responses import JSONResponse
from pydantic import BaseModel, Field

import native_core
from access import NO_CACHE, require_admin
from agenti.authz.access_control import require_permission
from agenti.reasoning import episodes, mission, sources, state, traces

admin_routes = APIRouter(prefix="/api/v5/reasoning", tags=["Reasoning"], dependencies=[Depends(require_admin)])
READ, MANAGE = ["reasoning.read"], ["reasoning.manage"]
NODE = "local"


class ModeBody(BaseModel):
    mode: Literal["off", "shadow", "active"]
    force: bool = False


class GateBody(BaseModel):
    min_days: int = Field(7, ge=1, le=30)
    min_samples: int = Field(200, ge=1, le=1_000_000)
    min_agreement_bps: int = Field(9500, ge=0, le=10_000)
    max_invalid_bps: int = Field(500, ge=0, le=10_000)
    max_wrong_action: int = Field(0, ge=0, le=1_000)
    min_checkable_bps: int = Field(9000, ge=0, le=10_000)


class ConfigBody(BaseModel):
    retrieve_limit: int = Field(8, ge=1, le=24)
    max_corrections: int = Field(1, ge=0, le=3)
    cache_capacity: int = Field(512, ge=1, le=100_000)
    cache_ttl_ms: int = Field(86_400_000, ge=1_000, le=2_592_000_000)
    understand_threshold_bps: int = Field(8500, ge=0, le=10_000)
    gate: GateBody = Field(default_factory=GateBody)


def respond(payload) -> JSONResponse:
    return JSONResponse(payload, headers=NO_CACHE)


def allow(user: str, capability: str) -> None:
    require_permission(user, capability, NODE)


def engine():
    try:
        return state.engine()
    except state.Unavailable as exc:
        raise HTTPException(503, "native_unavailable") from exc


def snapshot() -> dict:
    current = engine()
    inventory = sources.sync()
    return {**json.loads(current.status(state.now_ms())), "config": json.loads(current.config()),
            "inventory": {"count": inventory["count"], "inferred": inventory["inferred"]}, "emergency_off": state.emergency_off()}


@admin_routes.get("/status", openapi_extra={"x-nuxiva-capabilities": READ})
async def status(user: str = Depends(require_admin)):
    allow(user, "reasoning.read")
    if not state.ready():
        return respond({"native": False})
    return respond({"native": True, **snapshot()})


@admin_routes.get("/traces", openapi_extra={"x-nuxiva-capabilities": READ})
async def recent(limit: int = Query(50, ge=1, le=traces.MAX_TRACES), user: str = Depends(require_admin)):
    allow(user, "reasoning.read")
    return respond({"traces": traces.recent(limit)})


@admin_routes.post("/mode", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def set_mode(body: ModeBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    if body.mode != "off" and state.emergency_off():
        raise HTTPException(409, "reason.mode.emergency_off")
    try:
        engine().set_mode(body.mode, body.force, state.now_ms())
    except ValueError as exc:
        raise HTTPException(409, str(exc)) from exc
    state.save()
    return respond(snapshot())


@admin_routes.post("/kill", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def kill(user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    engine().kill()
    state.save()
    return respond(snapshot())


@admin_routes.put("/config", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def configure(body: ConfigBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    engine()
    try:
        state.save_config(body.model_dump_json())
    except ValueError as exc:
        raise HTTPException(422, str(exc)) from exc
    return respond(snapshot())


@admin_routes.post("/ledger/reset", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def reset_ledger(user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    engine().reset_ledger()
    state.save()
    return respond(snapshot())


@admin_routes.post("/inventory/refresh", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def refresh(user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    engine()
    sources.sync(force=True)
    return respond(snapshot())


class FeedbackBody(BaseModel):
    wrong_action: bool


@admin_routes.post("/feedback", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def feedback(body: FeedbackBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    if body.wrong_action:
        engine().record(json.dumps({"valid": True, "wrong_action": True}), state.now_ms())
        state.save()
    return respond(snapshot())


@admin_routes.get("/learning", openapi_extra={"x-nuxiva-capabilities": READ})
async def learning(user: str = Depends(require_admin)):
    allow(user, "reasoning.read")
    try:
        ready = episodes.learning()
    except state.Unavailable as exc:
        raise HTTPException(503, "native_unavailable") from exc
    return respond({"ready": ready})


LEARNED = state.ROOT / "learned"
MAX_DOC = 131_072


class ManifestBody(BaseModel):
    manifest: str = Field(min_length=2, max_length=MAX_DOC)


class ReceiptBody(BaseModel):
    receipt: str = Field(min_length=2, max_length=MAX_DOC)


def _learn(name: str):
    fn = native_core.symbol(name)
    if fn is None:
        raise HTTPException(503, "native_unavailable")
    return fn


def _refused(exc: ValueError) -> HTTPException:
    return HTTPException(422, str(exc)[:96])


@admin_routes.post("/learning/enable", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def learning_enable(user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    try:
        _learn("learn_init")(str(LEARNED))
    except ValueError as exc:
        raise _refused(exc) from exc
    return respond({"enabled": True})


@admin_routes.post("/learning/apply", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def learning_apply(body: ManifestBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    if not LEARNED.is_dir():
        return respond({"mode": "dry_run", "paths": []})
    try:
        return respond(json.loads(_learn("learn_apply")(str(LEARNED), body.manifest)))
    except ValueError as exc:
        raise _refused(exc) from exc


@admin_routes.post("/learning/undo", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def learning_undo(body: ReceiptBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    try:
        _learn("learn_undo")(str(LEARNED), body.receipt)
    except ValueError as exc:
        raise _refused(exc) from exc
    return respond({"undone": True})


class MissionBody(BaseModel):
    contract: str = Field(min_length=2, max_length=16_384)


@admin_routes.get("/mission", openapi_extra={"x-nuxiva-capabilities": READ})
async def mission_get(user: str = Depends(require_admin)):
    allow(user, "reasoning.read")
    try:
        raw = mission.load()
    except ValueError as exc:
        raise _refused(exc) from exc
    return respond({"contract": json.loads(raw) if raw else None})


@admin_routes.put("/mission", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def mission_set(body: MissionBody, user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    try:
        mission.save(body.contract)
    except state.Unavailable as exc:
        raise HTTPException(503, "native_unavailable") from exc
    except ValueError as exc:
        raise _refused(exc) from exc
    return respond({"contract": json.loads(body.contract)})


@admin_routes.delete("/mission", openapi_extra={"x-nuxiva-capabilities": MANAGE})
async def mission_clear(user: str = Depends(require_admin)):
    allow(user, "reasoning.manage")
    mission.clear()
    return respond({"contract": None})
