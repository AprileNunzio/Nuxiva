from __future__ import annotations

import re

from fastapi import APIRouter, HTTPException
from pydantic import BaseModel

from agenti.people import onboarding_engine

admin_routes = APIRouter()
FACT_ID_RX = re.compile(r"^[a-f0-9]{6,16}$")


class ConsentBody(BaseModel):
    granted: bool


class PauseChatBody(BaseModel):
    opt_out: bool = True


@admin_routes.get("/api/people/onboarding/active")
def get_active_onboarding():
    return onboarding_engine.orchestrator.snapshot()


@admin_routes.post("/api/people/onboarding/consent")
def post_onboarding_consent(body: ConsentBody):
    try:
        return onboarding_engine.orchestrator.set_consent(bool(body.granted))
    except ValueError as exc:
        raise HTTPException(409, str(exc)) from exc


@admin_routes.post("/api/people/onboarding/pause-chat")
def post_onboarding_pause_chat(body: PauseChatBody):
    try:
        return onboarding_engine.orchestrator.pause_chat(bool(body.opt_out))
    except ValueError as exc:
        raise HTTPException(409, str(exc)) from exc


@admin_routes.post("/api/people/onboarding/abort")
def post_onboarding_abort():
    return onboarding_engine.orchestrator.abort()


@admin_routes.delete("/api/people/onboarding/fact/{fact_id}")
def delete_onboarding_fact(fact_id: str):
    if not FACT_ID_RX.match(fact_id):
        raise HTTPException(400, "onboarding.invalid_fact_id")
    if not onboarding_engine.orchestrator.undo_fact(fact_id):
        raise HTTPException(404, "onboarding.fact_not_found")
    return {"ok": True, "snapshot": onboarding_engine.orchestrator.snapshot()}
