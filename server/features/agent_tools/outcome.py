from typing import Any, Dict

NOT_CONFIGURED = "not_configured"
APPROVAL_QUEUE_MISSING = "external_delivery_requires_approval_queue"
INTEGRATION_MISSING = "integration_not_configured"


def not_configured(tool: str, action: str, reason: str, **context: Any) -> Dict[str, Any]:
    return {
        **context,
        "status": NOT_CONFIGURED,
        "performed": False,
        "tool": tool,
        "action": action,
        "reason": reason,
    }


def performed(result: Dict[str, Any]) -> bool:
    return result.get("status") == "success" and result.get("performed") is not False
