MODES = {"cool": "cool", "heat": "heat", "heat_cool": "cool", "auto": "cool", "fan_only": "fan", "dry": "fan"}


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    active = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        mode = MODES.get(str(state.get("state")))
        if eid.startswith("climate.") and mode and not entity.get("hidden") and not entity.get("disabled"):
            attrs = state.get("attrs") or {}
            active.append({"mode": mode, "name": str(entity.get("name") or eid)[:40],
                           "temp": attrs.get("current_temperature"), "target": attrs.get("temperature")})
    if not active:
        return None
    active.sort(key=lambda x: x["name"])
    first = active[0]
    return {k: v for k, v in first.items() if v is not None}
