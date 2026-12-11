import os
from functools import lru_cache
from pathlib import Path
from typing import Optional

from fastapi import APIRouter, Depends, HTTPException, Path as PathParam, Query
from fastapi.responses import JSONResponse
from pydantic import ValidationError

from access import NO_CACHE, require_admin
from config import STATE_DIR, env_get
from agenti.outbound_approvals import delivery
from server.features.outbound_approvals.models import Channel, Decision, OutboundRequest, Status
from server.features.outbound_approvals.service import execute_approved
from server.features.outbound_approvals.store import (
    InvalidTransitionError,
    ItemNotFoundError,
    OutboundQueue,
    QueueError,
)

admin_routes = APIRouter()
delivery.install()
_BASE = "/api/v1/outbound-approvals"
_ITEM = PathParam(pattern=r"^[0-9a-f]{32}$")


def _root() -> Path:
    override = os.environ.get("NUXIVA_OUTBOUND_DATA", "").strip()
    return Path(override) if override and os.path.isabs(override) else Path(STATE_DIR) / "outbound_approvals"


@lru_cache(maxsize=1)
def _queue() -> OutboundQueue:
    return OutboundQueue(str(_root() / "queue.json"), lambda: env_get("NUXIVA_SECRET_KEY", ""))


def submit(channel: Channel, target: str, summary: str, payload: dict, requested_by: str = "assistant") -> dict:
    try:
        item = _queue().submit(OutboundRequest(channel=channel, target=target, summary=summary, payload=payload, requested_by=requested_by))
    except ValidationError:
        return {"status": "error", "performed": False, "reason": "invalid_request"}
    except QueueError:
        return {"status": "not_configured", "performed": False, "reason": "approval_queue_unavailable"}
    return {"status": "pending_approval", "performed": False, "approval_id": item.id, "expires_at": item.expires_at.isoformat()}


def _public(item) -> dict:
    return item.model_dump(mode="json", exclude={"seal"})


@admin_routes.get(f"{_BASE}/items")
async def list_items(status: Optional[Status] = Query(default=None), _: str = Depends(require_admin)):
    try:
        items = _queue().list(status)
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return JSONResponse({"status": "success", "items": [_public(i) for i in items]}, headers=NO_CACHE)


@admin_routes.post(_BASE + "/items/{item_id}/decision")
async def decide_item(decision: Decision, item_id: str = _ITEM, admin: str = Depends(require_admin)):
    queue = _queue()
    try:
        item = queue.decide(item_id, decision.approve, admin)
        if decision.approve:
            item = await execute_approved(queue, item_id)
    except ItemNotFoundError as exc:
        raise HTTPException(404, "item_not_found") from exc
    except InvalidTransitionError as exc:
        raise HTTPException(409, "invalid_state") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return JSONResponse({"status": "success", "item": _public(item)}, headers=NO_CACHE)
