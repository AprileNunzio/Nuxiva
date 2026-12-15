from __future__ import annotations

from fastapi import APIRouter, HTTPException, Request

import json

from access import require_admin
from config import STATE_DIR

routes = APIRouter()


@routes.get("/api/ear/synapse")
async def get_synapse_snapshot(request: Request):
    require_admin(request)
    from agenti.ear import synapse_engine

    return synapse_engine.synapse_hub.snapshot()


@routes.get("/api/ear/synapse/live")
async def get_live_ambient(request: Request):
    require_admin(request)
    try:
        link = json.loads((STATE_DIR / "ear_link.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {"available": False}
    ambient = link.get("ambient")
    if not isinstance(ambient, dict):
        return {"available": False}
    return {"available": True, "at": link.get("at"), **ambient}


@routes.post("/api/ear/synapse/visual")
async def post_visual_context(request: Request):
    require_admin(request)
    from agenti.ear import av_fusion

    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "synapse.invalid_body")
    ctx = av_fusion.visual_store.update(body)
    return {
        "ok": True,
        "tv_on": ctx.tv_on,
        "room": ctx.room,
        "speaker_visible": ctx.speaker_visible,
        "lips_moving": ctx.lips_moving,
    }


@routes.post("/api/ear/synapse/evaluate")
async def post_synapse_evaluate(request: Request):
    require_admin(request)
    from agenti.ear import synapse_engine

    body = await request.json()
    facts = body.get("facts") if isinstance(body, dict) and isinstance(body.get("facts"), dict) else {}
    details = body.get("details") if isinstance(body, dict) and isinstance(body.get("details"), dict) else {}
    novelty = float(body.get("novelty_score") or 0.2) if isinstance(body, dict) else 0.2
    return synapse_engine.synapse_hub.evaluate(facts, details, novelty)


@routes.post("/api/ear/synapse/reinforce")
async def post_synapse_reinforce(request: Request):
    require_admin(request)
    from agenti.ear import synapse_engine

    body = await request.json()
    if not isinstance(body, dict):
        raise HTTPException(400, "synapse.invalid_body")
    src = str(body.get("source") or "")
    dst = str(body.get("target") or "")
    weight = body.get("weight")
    if weight is not None:
        try:
            row = synapse_engine.synapse_hub.distill_edge(src, dst, float(weight))
            return {"ok": True, "edge": row}
        except ValueError as exc:
            raise HTTPException(400, str(exc)) from exc
    w = synapse_engine.synapse_hub.reinforce(src, dst, bool(body.get("positive", True)))
    if w is None:
        raise HTTPException(404, "synapse.edge_not_found")
    return {"ok": True, "weight": round(w, 3)}


@routes.delete("/api/ear/synapse/edge")
async def delete_synapse_edge(request: Request):
    require_admin(request)
    from agenti.ear import synapse_engine

    src = str(request.query_params.get("source") or "")
    dst = str(request.query_params.get("target") or "")
    if not synapse_engine.synapse_hub.remove_edge(src, dst):
        raise HTTPException(404, "synapse.edge_not_found")
    return {"ok": True}
