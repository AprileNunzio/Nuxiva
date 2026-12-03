from datetime import datetime, timezone

FROM_HOUR = 17
WINDOW = 0.8
HALF = 29.530588853 / 2


def _event(days: float) -> str:
    if abs(days - HALF) <= WINDOW:
        return "full"
    if days <= WINDOW or days >= 2 * HALF - WINDOW:
        return "new"
    return ""


def source() -> dict | None:
    now = datetime.now()
    if now.hour < FROM_HOUR:
        return None
    from agenti.weather.astro import moon
    from agenti.weather.latest import payload
    info = moon(now.astimezone(timezone.utc))
    event = _event(info["age"])
    if not event:
        return None
    data = payload() or {}
    icon = str((data.get("current") or {}).get("icon") or "")
    clear = icon in ("clear", "night") if icon else None
    if event == "new" and clear is False:
        return None
    return {"level": event, "illumination": info["illumination"], "age": info["age"], "clear": clear,
            "next": info["next_new"] if event == "full" else info["next_full"], "place": str(data.get("location") or "")[:60]}
