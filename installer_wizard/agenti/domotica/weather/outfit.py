COMFORT = 22.0
LAYER_STEP = 6.0
MAX_LAYERS = 4
RAINY = 50
WET_MM = 1.0
WINDY = 50
CHILL_FROM = 20.0
COLD = 5.0
HOT = 30.0
SWING = 5.0
UV_HIGH = 6.0


def _num(value) -> float | None:
    return float(value) if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def effective(day: dict) -> float | None:
    low = _num(day.get("feels_min")) if _num(day.get("feels_min")) is not None else _num(day.get("tmin"))
    high = _num(day.get("feels_max")) if _num(day.get("feels_max")) is not None else _num(day.get("tmax"))
    if low is None or high is None:
        return None
    gust = _num(day.get("gust")) or 0.0
    return low * 0.6 + high * 0.4 - max(0.0, gust - CHILL_FROM) / 10


def advise(day: dict, today: dict | None = None) -> dict:
    feel = effective(day)
    rain, rain_sum, snow = _num(day.get("rain")) or 0.0, _num(day.get("rain_sum")) or 0.0, _num(day.get("snow_sum")) or 0.0
    gust, uv, tmax = _num(day.get("gust")) or 0.0, _num(day.get("uv")) or 0.0, _num(day.get("tmax"))
    layers = 0 if feel is None else max(0, min(MAX_LAYERS, round((COMFORT - feel) / LAYER_STEP)))
    wet = rain >= RAINY or rain_sum >= WET_MM
    items = [name for name, on in (("umbrella", wet and snow == 0), ("boots", snow > 0), ("gloves", feel is not None and feel <= COLD),
                                   ("windproof", gust >= WINDY), ("sunscreen", uv >= UV_HIGH), ("light", feel is not None and feel >= 26)) if on]
    swing = None
    if today and tmax is not None and _num(today.get("tmax")) is not None:
        swing = round(tmax - float(today["tmax"]))
    reasons = [name for name, on in (("rain", wet and snow == 0), ("snow", snow > 0), ("cold", feel is not None and feel <= COLD),
                                     ("hot", tmax is not None and tmax >= HOT), ("wind", gust >= WINDY),
                                     ("swing", swing is not None and abs(swing) >= SWING)) if on]
    return {"layers": layers, "items": items, "reasons": reasons, "swing": swing,
            "feel": None if feel is None else round(feel, 1), "notable": bool(reasons)}
