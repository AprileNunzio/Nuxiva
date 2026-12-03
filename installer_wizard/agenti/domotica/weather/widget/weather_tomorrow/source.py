from datetime import datetime

FROM_HOUR = 17
TO_HOUR = 24
FIELDS = ("iso", "icon", "tmin", "tmax", "feels_min", "feels_max", "rain", "rain_sum", "snow_sum", "gust", "uv", "sunrise")


def source() -> dict | None:
    if not FROM_HOUR <= datetime.now().hour < TO_HOUR:
        return None
    from agenti.weather.latest import payload as latest
    payload = latest()
    days = (payload or {}).get("days") or []
    if len(days) < 2:
        return None
    from agenti.weather.outfit import advise
    advice = advise(days[1], days[0])
    if not advice["notable"]:
        return None
    return {"place": str(payload.get("location") or "")[:60], "day": {k: days[1].get(k) for k in FIELDS}, "advice": advice,
            "level": "warn" if {"snow", "cold", "wind"} & set(advice["reasons"]) else "info"}
