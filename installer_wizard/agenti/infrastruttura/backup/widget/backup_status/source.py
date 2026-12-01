import time

GRACE = 0.5
NEVER_AFTER = 3600


def _state(status: dict, failure: dict, now: float) -> dict | None:
    items = status.get("items") or []
    last = items[0] if items else None
    hours = int(status.get("interval_hours") or 0)
    base = {"last": round(last["created"], 1) if last else None, "count": len(items), "size": int(status.get("total_size") or 0),
            "hours": hours, "next": status.get("next"), "verified": bool(last and last.get("sha256"))}
    if failure.get("ts"):
        return {**base, "level": "failed", "failed": round(float(failure["ts"]), 1)}
    if not status.get("enabled") or hours == 0:
        return None
    if last is None:
        return {**base, "level": "never"}
    if now - last["created"] > hours * 3600 * (1 + GRACE) + NEVER_AFTER:
        return {**base, "level": "overdue", "late": round(now - last["created"] - hours * 3600)}
    return None


def source() -> dict | None:
    from agenti.backup import service
    return _state(service.status(), dict(service.failure), time.time())
