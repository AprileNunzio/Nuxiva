from datetime import datetime

COLD_DAY = 17.0
COLD_NIGHT = 15.0
HOT = 28.0
INDOOR_HINTS = frozenset({"motion", "occupancy", "presence"})
MAX_ROOMS = 6


def _value(state: dict) -> float | None:
    unit = str((state.get("attrs") or {}).get("unit_of_measurement") or "")
    try:
        value = float(state.get("state"))
    except (TypeError, ValueError):
        return None
    if unit in ("°F", "℉"):
        value = (value - 32) * 5 / 9
    return round(value, 1) if -30 <= value <= 60 else None


def _indoor(brain, ids: list) -> bool:
    for eid in ids:
        entity = brain.entities.get(eid) or {}
        if entity.get("domain") == "climate" or (entity.get("domain") == "binary_sensor" and entity.get("device_class") in INDOOR_HINTS):
            return True
    return False


def verdict(value: float, hour: int) -> str:
    if value >= HOT:
        return "hot"
    return "cold" if value < (COLD_NIGHT if hour < 7 or hour >= 23 else COLD_DAY) else ""


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    hour = datetime.now().hour
    rows = []
    for aid, ids in brain.area_entities.items():
        if not _indoor(brain, ids):
            continue
        temps = [v for eid in ids if (brain.entities.get(eid) or {}).get("domain") == "sensor" and (brain.entities.get(eid) or {}).get("device_class") == "temperature"
                 and (v := _value(brain.states.get(eid) or {})) is not None]
        if not temps:
            continue
        value = round(sum(temps) / len(temps), 1)
        state = verdict(value, hour)
        if state:
            climate = next((eid for eid in ids if eid.startswith("climate.")), "")
            rows.append({"area": str((brain.areas.get(aid) or {}).get("name") or aid)[:40], "temp": value, "state": state, "climate": climate[:90]})
    if not rows:
        return None
    rows.sort(key=lambda r: -abs(r["temp"] - 21))
    return {"level": rows[0]["state"], "rooms": rows[:MAX_ROOMS]}
