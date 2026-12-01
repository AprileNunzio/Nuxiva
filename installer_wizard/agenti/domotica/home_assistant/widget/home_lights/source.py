MAX_ROOMS = 8
MAX_LIGHTS = 8
MAX_SCENES = 6


def _usable(brain, eid: str) -> bool:
    e = brain.entities.get(eid) or {}
    return bool(e.get("controllable")) and not e.get("hidden") and not e.get("disabled") and eid in brain.states


def _level(attrs: dict) -> int | None:
    value = attrs.get("brightness")
    return round(value / 2.55) if isinstance(value, (int, float)) and not isinstance(value, bool) and 0 <= value <= 255 else None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    occupied = set(brain.occupied or [])
    rooms = []
    for aid, area in brain.areas.items():
        ids = [eid for eid in brain.area_entities.get(aid, []) if eid.startswith("light.") and _usable(brain, eid)]
        lights = [{"id": eid, "name": str(brain.entities[eid]["name"])[:40], "on": brain.states[eid].get("state") == "on",
                   "level": _level(brain.states[eid].get("attrs") or {})} for eid in ids[:MAX_LIGHTS]]
        if not any(x["on"] for x in lights):
            continue
        sensed = brain.room_status(aid)["has_sensors"]
        rooms.append({"area": str(area.get("name") or aid)[:40], "occupied": aid in occupied, "sensed": sensed, "lights": lights})
    if not rooms:
        return None
    scenes = [{"id": eid, "name": str(e["name"])[:40]} for eid, e in brain.entities.items() if e.get("domain") == "scene" and _usable(brain, eid)]
    rooms.sort(key=lambda r: (r["occupied"] or not r["sensed"], r["area"]))
    waste = any(r["sensed"] and not r["occupied"] for r in rooms)
    return {"level": "waste" if waste else "on", "rooms": rooms[:MAX_ROOMS], "scenes": scenes[:MAX_SCENES]}
