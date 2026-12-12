def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if not eid.startswith("sensor.") or entity.get("hidden") or entity.get("disabled"):
            continue
        if (state.get("attrs") or {}).get("device_class") != "temperature":
            continue
        try:
            value = float(state.get("state"))
        except (TypeError, ValueError):
            continue
        if -40 <= value <= 80:
            return {"temp": value, "name": str(entity.get("name") or eid)[:40]}
    return None
