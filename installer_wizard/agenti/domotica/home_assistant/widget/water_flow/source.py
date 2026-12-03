import time
from datetime import datetime

MIN_FLOW = 0.05
LONG = 2700.0
NIGHT_LONG = 900.0
NIGHT = (0, 6)
MAX_ITEMS = 4
UNITS = {"l/min": 1.0, "l/h": 1 / 60, "m³/h": 1000 / 60, "m3/h": 1000 / 60, "gal/min": 3.785}

_since: dict[str, float] = {}


def _flow(entity: dict, state: dict) -> float | None:
    attrs = state.get("attrs") or {}
    if entity.get("domain") != "sensor" or (entity.get("device_class") or attrs.get("device_class")) != "volume_flow_rate":
        return None
    scale = UNITS.get(str(attrs.get("unit_of_measurement") or "").strip().lower())
    try:
        value = float(state.get("state")) * scale if scale else None
    except (TypeError, ValueError):
        return None
    return value if value is not None and 0 <= value <= 500 else None


def track(eid: str, flow: float, now: float) -> float:
    if flow < MIN_FLOW:
        _since.pop(eid, None)
        return 0.0
    return now - _since.setdefault(eid, now)


def suspicious(running: float, hour: int) -> bool:
    return running >= (NIGHT_LONG if NIGHT[0] <= hour < NIGHT[1] else LONG)


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    now, hour = time.time(), datetime.now().hour
    rows = []
    for eid, entity in brain.entities.items():
        flow = _flow(entity, brain.states.get(eid) or {}) if not entity.get("disabled") else None
        if flow is None:
            continue
        running = track(eid, flow, now)
        if suspicious(running, hour):
            rows.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "flow": round(flow, 2), "running": round(running),
                         "litres": round(flow * running / 60)})
    if not rows:
        return None
    rows.sort(key=lambda r: -r["running"])
    return {"level": "leak", "night": NIGHT[0] <= hour < NIGHT[1], "items": rows[:MAX_ITEMS]}
