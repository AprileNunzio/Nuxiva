import time
from datetime import datetime

OPENINGS = frozenset({"window", "door", "opening"})
GRACE = 120
MAX_ROOMS = 6


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def _number(value) -> float | None:
    return round(float(value), 1) if isinstance(value, (int, float)) and not isinstance(value, bool) else None


def _heating(state: dict) -> bool:
    attrs = state.get("attrs") or {}
    return attrs.get("hvac_action") in ("heating", "cooling") or (attrs.get("hvac_action") is None and state.get("state") in ("heat", "cool", "heat_cool"))


def _room(brain, aid: str, ids: list, now: float) -> dict | None:
    climates = [eid for eid in ids if eid.startswith("climate.") and _heating(brain.states.get(eid) or {})]
    if not climates:
        return None
    opened = []
    for eid in ids:
        entity, state = brain.entities.get(eid) or {}, brain.states.get(eid) or {}
        kind = entity.get("device_class") or (state.get("attrs") or {}).get("device_class")
        since = _stamp(state.get("lc"))
        if entity.get("domain") == "binary_sensor" and kind in OPENINGS and state.get("state") == "on" and (since is None or now - since >= GRACE):
            opened.append({"name": str(entity.get("name") or eid)[:40], "since": since})
    if not opened:
        return None
    climate = climates[0]
    attrs = brain.states[climate].get("attrs") or {}
    return {"area": str((brain.areas.get(aid) or {}).get("name") or aid)[:40], "climate": climate[:90],
            "mode": "cool" if attrs.get("hvac_action") == "cooling" or brain.states[climate].get("state") == "cool" else "heat",
            "current": _number(attrs.get("current_temperature")), "target": _number(attrs.get("temperature")),
            "can_off": bool((brain.entities.get(climate) or {}).get("controllable")), "openings": opened[:4],
            "since": min((o["since"] for o in opened if o["since"]), default=None)}


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    now = time.time()
    rooms = [r for aid, ids in brain.area_entities.items() if (r := _room(brain, aid, ids, now))]
    if not rooms:
        return None
    rooms.sort(key=lambda r: r["since"] or now)
    return {"level": "waste", "rooms": rooms[:MAX_ROOMS]}
