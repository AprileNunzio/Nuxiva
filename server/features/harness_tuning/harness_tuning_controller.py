import os
from functools import lru_cache
from typing import Annotated, Any, Dict, Optional

from fastapi import APIRouter, Depends, HTTPException, Path, Query

from server.config.env import settings
from server.core.security_guard.rbac_controller import require_rbac_admin
from server.features.harness_tuning.inbox import ingest
from server.features.harness_tuning.models import Decision, Status, SubmissionBatch
from server.features.harness_tuning.queue_store import (
    AlreadyDecidedError,
    ApprovalQueue,
    ItemNotFoundError,
    QueueError,
    QueueFullError,
)

harness_tuning_router = APIRouter(
    prefix="/harness-tuning",
    tags=["harness-tuning"],
    dependencies=[Depends(require_rbac_admin)],
)

ItemId = Annotated[str, Path(pattern=r"^[0-9a-f]{32}$")]
Admin = Annotated[str, Depends(require_rbac_admin)]


@lru_cache(maxsize=1)
def get_queue() -> ApprovalQueue:
    return ApprovalQueue(os.path.join(settings.DATA_DIR, "harness_tuning", "queue.json"))


@lru_cache(maxsize=1)
def get_inbox_dir() -> str:
    return os.path.join(settings.DATA_DIR, "harness_tuning", "inbox")


Queue = Annotated[ApprovalQueue, Depends(get_queue)]
InboxDir = Annotated[str, Depends(get_inbox_dir)]


@harness_tuning_router.get("/pending")
async def list_items(queue: Queue, status: Optional[Status] = Query(default=None)) -> Dict[str, Any]:
    try:
        items = queue.list(status)
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return {"status": "success", "items": [item.model_dump(mode="json") for item in items]}


@harness_tuning_router.post("/pending", status_code=201)
async def submit_items(batch: SubmissionBatch, queue: Queue) -> Dict[str, Any]:
    try:
        created = queue.submit(list(batch.items))
    except QueueFullError as exc:
        raise HTTPException(507, "queue_full") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return {"status": "success", "items": [item.model_dump(mode="json") for item in created]}


@harness_tuning_router.post("/pending/{item_id}/decision")
async def decide_item(item_id: ItemId, decision: Decision, queue: Queue, admin: Admin) -> Dict[str, Any]:
    try:
        item = queue.decide(item_id, decision.approve, admin)
    except ItemNotFoundError as exc:
        raise HTTPException(404, "item_not_found") from exc
    except AlreadyDecidedError as exc:
        raise HTTPException(409, "already_decided") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return {"status": "success", "item": item.model_dump(mode="json")}


@harness_tuning_router.post("/ingest")
async def ingest_inbox(queue: Queue, inbox: InboxDir) -> Dict[str, Any]:
    try:
        result = ingest(queue, inbox)
    except (QueueError, OSError) as exc:
        raise HTTPException(500, "ingest_unavailable") from exc
    return {
        "status": "success",
        "accepted": result.accepted,
        "rejected": result.rejected,
        "deferred": result.deferred,
    }
