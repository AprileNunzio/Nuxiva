from typing import Any, Awaitable, Callable, Dict

from server.features.outbound_approvals.models import Channel

Executor = Callable[[str, Dict[str, Any]], Awaitable[Dict[str, Any]]]


async def _not_configured(target: str, payload: Dict[str, Any]) -> Dict[str, Any]:
    return {"status": "not_configured", "performed": False, "reason": "integration_not_configured"}


_EXECUTORS: Dict[Channel, Executor] = {}


def register(channel: Channel, executor: Executor) -> None:
    _EXECUTORS[channel] = executor


def executor_for(channel: Channel) -> Executor:
    return _EXECUTORS.get(channel, _not_configured)


def reset() -> None:
    _EXECUTORS.clear()
