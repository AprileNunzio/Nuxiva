import time

LEVELS = ("yellow", "orange", "red")
SEVERITIES = ("minor", "moderate", "severe", "extreme")
MAX_ITEMS = 4


def _rank(alert: dict) -> int:
    level = alert.get("level")
    if level in LEVELS:
        return LEVELS.index(level) + 1
    return max(0, SEVERITIES.index(alert["severity"]) if alert.get("severity") in SEVERITIES else 0)


def _row(alert: dict) -> dict:
    rank = _rank(alert)
    return {"event": str(alert.get("event") or "")[:120], "headline": str(alert.get("headline") or "")[:200],
            "description": str(alert.get("description") or "")[:600], "area": str(alert.get("area") or "")[:120],
            "onset": alert.get("onset"), "expires": alert.get("expires"), "rank": rank, "color": LEVELS[min(2, max(0, rank - 1))]}


def _live(alert: dict, now: float) -> bool:
    expires = alert.get("expires")
    return not isinstance(expires, (int, float)) or expires > now


def source() -> dict | None:
    from agenti.weather.latest import payload
    data = payload()
    alerts = (data or {}).get("alerts") or []
    now = time.time()
    rows = [_row(a) for a in alerts if isinstance(a, dict) and a.get("event") and _live(a, now)]
    if not rows:
        return None
    rows.sort(key=lambda r: (-r["rank"], r["onset"] or 0))
    top = rows[0]["color"]
    return {"level": top, "place": str(data.get("location") or "")[:60], "items": rows[:MAX_ITEMS]}
