OPEN = frozenset({"open", "opening"})
WIND_GUST = 40.0
MAX_ITEMS = 6


def _risk() -> str:
    from agenti.weather.latest import payload
    data = payload(1800) or {}
    rain = [s.get("rain") for s in (data.get("nowcast") or [])[:4] if isinstance(s, dict)]
    if any(isinstance(r, (int, float)) and r >= 0.2 for r in rain):
        return "rain"
    hours = (data.get("hourly") or [])[:3]
    gusts = [h.get("gust") for h in hours if isinstance(h, dict)]
    if any(isinstance(g, (int, float)) and g >= WIND_GUST for g in gusts):
        return "wind"
    return ""


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    covers = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        kind = entity.get("device_class") or (state.get("attrs") or {}).get("device_class")
        if entity.get("domain") == "cover" and kind == "awning" and not entity.get("disabled") and state.get("state") in OPEN:
            covers.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "can_close": bool(entity.get("controllable"))})
    if not covers:
        return None
    risk = _risk()
    if not risk:
        return None
    return {"level": risk, "items": covers[:MAX_ITEMS]}
