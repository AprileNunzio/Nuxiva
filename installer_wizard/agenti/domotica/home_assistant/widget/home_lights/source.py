MAX_ROOMS = 8
MAX_LIGHTS = 12
MAX_SCENES = 6


def _usable(brain, eid: str) -> bool:
    e = brain.entities.get(eid) or {}
    return bool(e.get("controllable")) and not e.get("hidden") and not e.get("disabled") and eid in brain.states


def _level(attrs: dict) -> int | None:
    value = attrs.get("brightness")
    return round(value / 2.55) if isinstance(value, (int, float)) and not isinstance(value, bool) and 0 <= value <= 255 else None


def _pack_light(brain, eid: str) -> dict:
    return {
        "id": eid,
        "name": str(brain.entities[eid]["name"])[:40],
        "on": brain.states[eid].get("state") == "on",
        "level": _level(brain.states[eid].get("attrs") or {}),
    }


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    occupied = set(brain.occupied or [])
    rooms = []
    seen: set[str] = set()
    for aid, area in brain.areas.items():
        ids = [eid for eid in brain.area_entities.get(aid, []) if eid.startswith("light.") and _usable(brain, eid)]
        seen.update(ids)
        lights = [_pack_light(brain, eid) for eid in ids[:MAX_LIGHTS]]
        lights.sort(key=lambda x: (not x["on"], x["name"]))
        if not any(x["on"] for x in lights):
            continue
        sensed = brain.room_status(aid)["has_sensors"]
        rooms.append({"area": str(area.get("name") or aid)[:40], "occupied": aid in occupied, "sensed": sensed, "lights": lights})
    unassigned = [
        _pack_light(brain, eid)
        for eid in brain.entities
        if eid.startswith("light.") and eid not in seen and _usable(brain, eid)
    ]
    unassigned.sort(key=lambda x: (not x["on"], x["name"]))
    if any(x["on"] for x in unassigned):
        rooms.append({"area": "", "occupied": False, "sensed": False, "lights": unassigned[:MAX_LIGHTS]})
    if not rooms:
        return None
    scenes = [{"id": eid, "name": str(e["name"])[:40]} for eid, e in brain.entities.items() if e.get("domain") == "scene" and _usable(brain, eid)]
    rooms.sort(key=lambda r: (r["occupied"] or not r["sensed"], -sum(1 for x in r["lights"] if x["on"]), r["area"]))
    waste = any(r["sensed"] and not r["occupied"] for r in rooms)
    return {"level": "waste" if waste else "on", "rooms": rooms[:MAX_ROOMS], "scenes": scenes[:MAX_SCENES]}
