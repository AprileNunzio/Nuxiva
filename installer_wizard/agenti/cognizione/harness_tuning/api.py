import os
from functools import lru_cache
from pathlib import Path
from typing import Optional

from fastapi import APIRouter, Depends, HTTPException, Path as PathParam, Query
from fastapi.responses import JSONResponse

from access import NO_CACHE, require_admin
from config import STATE_DIR
from server.features.harness_tuning.inbox import ingest
from server.features.harness_tuning.models import Decision, Status, SubmissionBatch
from server.features.harness_tuning.queue_store import (
    AlreadyDecidedError,
    ApprovalQueue,
    ItemNotFoundError,
    QueueError,
    QueueFullError,
)

admin_routes = APIRouter()
_BASE = "/api/v1/harness-tuning"
_ITEM = PathParam(pattern=r"^[0-9a-f]{32}$")


def _root() -> Path:
    override = os.environ.get("NUXIVA_HARNESS_DATA", "").strip()
    return Path(override) if override and os.path.isabs(override) else Path(STATE_DIR) / "harness_tuning"


@lru_cache(maxsize=1)
def _queue() -> ApprovalQueue:
    return ApprovalQueue(str(_root() / "queue.json"))


def _items(items) -> dict:
    return {"status": "success", "items": [item.model_dump(mode="json") for item in items]}


@admin_routes.get(f"{_BASE}/pending")
async def list_items(status: Optional[Status] = Query(default=None), _: str = Depends(require_admin)):
    try:
        return JSONResponse(_items(_queue().list(status)), headers=NO_CACHE)
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc


@admin_routes.post(f"{_BASE}/pending", status_code=201)
async def submit_items(batch: SubmissionBatch, _: str = Depends(require_admin)):
    try:
        created = _queue().submit(list(batch.items))
    except QueueFullError as exc:
        raise HTTPException(507, "queue_full") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return JSONResponse(_items(created), status_code=201, headers=NO_CACHE)


@admin_routes.post(_BASE + "/pending/{item_id}/decision")
async def decide_item(decision: Decision, item_id: str = _ITEM, admin: str = Depends(require_admin)):
    try:
        item = _queue().decide(item_id, decision.approve, admin)
    except ItemNotFoundError as exc:
        raise HTTPException(404, "item_not_found") from exc
    except AlreadyDecidedError as exc:
        raise HTTPException(409, "already_decided") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return JSONResponse({"status": "success", "item": item.model_dump(mode="json")}, headers=NO_CACHE)


@admin_routes.post(f"{_BASE}/ingest")
async def ingest_inbox(_: str = Depends(require_admin)):
    try:
        result = ingest(_queue(), str(_root() / "inbox"))
    except (QueueError, OSError) as exc:
        raise HTTPException(500, "ingest_unavailable") from exc
    return JSONResponse(
        {"status": "success", "accepted": result.accepted, "rejected": result.rejected, "deferred": result.deferred},
        headers=NO_CACHE,
    )
