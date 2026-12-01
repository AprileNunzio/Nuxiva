import time
from datetime import datetime

FROM_HOUR = 17
TO_HOUR = 24
STALE = 6 * 3600
FIELDS = ("iso", "icon", "tmin", "tmax", "feels_min", "feels_max", "rain", "rain_sum", "snow_sum", "gust", "uv", "sunrise")


def _latest() -> dict | None:
    from agenti.weather import provider
    hits = [hit for hit in list(provider.cache.values()) if isinstance(hit, tuple) and len(hit) == 2]
    if not hits:
        return None
    at, payload = max(hits, key=lambda h: h[0])
    return payload if time.time() - at < STALE else None


def source() -> dict | None:
    if not FROM_HOUR <= datetime.now().hour < TO_HOUR:
        return None
    payload = _latest()
    days = (payload or {}).get("days") or []
    if len(days) < 2:
        return None
    from agenti.weather.outfit import advise
    advice = advise(days[1], days[0])
    if not advice["notable"]:
        return None
    return {"place": str(payload.get("location") or "")[:60], "day": {k: days[1].get(k) for k in FIELDS}, "advice": advice,
            "level": "warn" if {"snow", "cold", "wind"} & set(advice["reasons"]) else "info"}
