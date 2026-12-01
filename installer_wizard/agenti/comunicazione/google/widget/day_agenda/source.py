import time
from datetime import date, datetime

HORIZON = 36 * 3600
STALE = 1800
SOON = 1800
MAX_ITEMS = 8
KINDS = ("appointment", "event", "birthday")


def _ts(value) -> float | None:
    if isinstance(value, datetime):
        return value.timestamp()
    if not isinstance(value, str) or not value:
        return None
    try:
        parsed = datetime.fromisoformat(value.replace("Z", "+00:00"))
    except ValueError:
        return None
    return (parsed if parsed.tzinfo else parsed.astimezone()).timestamp()


def _day_end(start: float) -> float:
    day = date.fromtimestamp(start)
    return datetime(day.year, day.month, day.day, 23, 59, 59).timestamp()


def _items(events: list[dict], now: float, private: bool) -> list[dict]:
    out = []
    for e in events:
        start = _ts(e.get("start"))
        if start is None:
            continue
        end = _ts(e.get("end")) or (_day_end(start) if e.get("all_day") else start + 3600)
        if end <= now or start > now + HORIZON:
            continue
        out.append({"title": str(e.get("title") or "")[:100] if private else "", "where": str(e.get("where") or "")[:80] if private else "",
                    "start": round(start, 1), "end": round(end, 1), "all_day": bool(e.get("all_day")),
                    "kind": e.get("kind") if e.get("kind") in KINDS else "appointment", "now": start <= now < end})
    return out[:MAX_ITEMS]


def source() -> dict | None:
    from agenti.google.notify import notifier
    from agenti.people import identity
    now = time.time()
    for profile in identity.present():
        cached = notifier.agenda.get(profile["slug"])
        if not cached or now - cached[0] > STALE:
            continue
        private = identity.alone(profile)
        items = _items(cached[1], now, private)
        if not items:
            continue
        soon = any(not i["all_day"] and 0 <= i["start"] - now <= SOON for i in items)
        return {"level": "soon" if soon else "later", "person": identity.first_name(profile)[:40], "private": private, "items": items}
    return None
