from typing import Annotated, Any, Dict, Optional

from fastapi import APIRouter, Depends, HTTPException, Path, Query

from server.core.security_guard.rbac_controller import require_rbac_admin
from server.features.outbound_approvals.models import Decision, Status
from server.features.outbound_approvals.service import execute_approved, get_outbound_queue
from server.features.outbound_approvals.store import (
    InvalidTransitionError,
    ItemNotFoundError,
    OutboundQueue,
    QueueError,
)

outbound_approvals_router = APIRouter(
    prefix="/outbound-approvals",
    tags=["outbound-approvals"],
    dependencies=[Depends(require_rbac_admin)],
)

ItemId = Annotated[str, Path(pattern=r"^[0-9a-f]{32}$")]
Admin = Annotated[str, Depends(require_rbac_admin)]
Queue = Annotated[OutboundQueue, Depends(get_outbound_queue)]


@outbound_approvals_router.get("/items")
async def list_items(queue: Queue, status: Optional[Status] = Query(default=None)) -> Dict[str, Any]:
    try:
        items = queue.list(status)
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return {"status": "success", "items": [item.model_dump(mode="json", exclude={"seal"}) for item in items]}


@outbound_approvals_router.post("/items/{item_id}/decision")
async def decide_item(item_id: ItemId, decision: Decision, queue: Queue, admin: Admin) -> Dict[str, Any]:
    try:
        item = queue.decide(item_id, decision.approve, str(admin))
        if decision.approve:
            item = await execute_approved(queue, item_id)
    except ItemNotFoundError as exc:
        raise HTTPException(404, "item_not_found") from exc
    except InvalidTransitionError as exc:
        raise HTTPException(409, "invalid_state") from exc
    except QueueError as exc:
        raise HTTPException(500, "queue_unavailable") from exc
    return {"status": "success", "item": item.model_dump(mode="json", exclude={"seal"})}
