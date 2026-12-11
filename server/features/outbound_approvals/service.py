import logging
import os
from functools import lru_cache
from typing import Any, Dict

from pydantic import ValidationError

from server.config.env import settings
from server.features.outbound_approvals.executors import executor_for
from server.features.outbound_approvals.models import Channel, OutboundItem, OutboundRequest
from server.features.outbound_approvals.store import OutboundQueue, QueueError

logger = logging.getLogger("nuxiva.outbound_approvals")


def queue_root() -> str:
    override = os.environ.get("NUXIVA_OUTBOUND_DATA", "").strip()
    return override if override and os.path.isabs(override) else os.path.join(settings.DATA_DIR, "outbound_approvals")


@lru_cache(maxsize=1)
def get_outbound_queue() -> OutboundQueue:
    return OutboundQueue(os.path.join(queue_root(), "queue.json"), lambda: settings.NUXIVA_SECRET_KEY)


def request_approval(channel: Channel, target: str, summary: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    context = {"channel": channel.value, "target": target, "summary": summary}
    try:
        item = get_outbound_queue().submit(
            OutboundRequest(channel=channel, target=target, summary=summary, payload=payload)
        )
    except ValidationError:
        return {**context, "status": "error", "performed": False, "reason": "invalid_request"}
    except QueueError as exc:
        logger.warning("Outbound queue unavailable: %s", exc)
        return {**context, "status": "not_configured", "performed": False, "reason": "approval_queue_unavailable"}
    return {
        **context,
        "status": "pending_approval",
        "performed": False,
        "approval_id": item.id,
        "expires_at": item.expires_at.isoformat(),
    }


async def execute_approved(queue: OutboundQueue, item_id: str) -> OutboundItem:
    item = queue.claim(item_id)
    try:
        result = await executor_for(item.channel)(item.target, item.payload)
    except Exception as exc:
        logger.warning("Outbound execution failed for %s: %s", item.channel.value, type(exc).__name__)
        return queue.finish(item_id, False, {"status": "error", "reason": type(exc).__name__})
    succeeded = result.get("status") == "success" and result.get("performed") is not False
    return queue.finish(item_id, succeeded, result)
