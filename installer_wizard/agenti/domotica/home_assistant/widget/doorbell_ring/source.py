import time
from datetime import datetime

WINDOW = 180.0


def _stamp(value) -> float | None:
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    now = time.time()
    rings = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        kind = entity.get("device_class") or (state.get("attrs") or {}).get("device_class")
        if entity.get("domain") != "event" or kind != "doorbell" or entity.get("disabled"):
            continue
        at = _stamp(state.get("state"))
        if at is not None and 0 <= now - at <= WINDOW:
            rings.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "at": round(at, 1)})
    if not rings:
        return None
    rings.sort(key=lambda r: -r["at"])
    from agenti.cameras import tracks
    tracks.ring(rings[0]["at"])
    return {"level": "ring", "items": rings[:3]}
