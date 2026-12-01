ACTIVE = {"cleaning": 2, "returning": 1, "error": 3, "paused": 1}
MAX_ITEMS = 3


def _battery(attrs: dict) -> int | None:
    value = attrs.get("battery_level")
    return round(value) if isinstance(value, (int, float)) and not isinstance(value, bool) and 0 <= value <= 100 else None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        status = state.get("state")
        if entity.get("domain") != "vacuum" or entity.get("disabled") or status not in ACTIVE:
            continue
        attrs = state.get("attrs") or {}
        rows.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "state": status, "battery": _battery(attrs),
                     "since": state.get("lc"), "fan": str(attrs.get("fan_speed") or "")[:24],
                     "can_dock": bool(entity.get("controllable")) and status in ("cleaning", "paused", "error"), "weight": ACTIVE[status]})
    if not rows:
        return None
    rows.sort(key=lambda r: -r["weight"])
    return {"level": "error" if rows[0]["state"] == "error" else "busy", "items": rows[:MAX_ITEMS]}
