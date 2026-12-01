CO2_STALE = 1000
CO2_BAD = 1500
DAMP = 65
WET = 75
DRY = 30
MAX_ROOMS = 6
KINDS = {"carbon_dioxide": "co2", "humidity": "hum", "temperature": "temp"}


def _value(state: dict) -> float | None:
    try:
        value = float(state.get("state"))
    except (TypeError, ValueError):
        return None
    return value if -60 <= value <= 10000 else None


def _readings(brain) -> dict:
    rooms = {}
    for aid, ids in brain.area_entities.items():
        for eid in ids:
            entity = brain.entities.get(eid) or {}
            kind = KINDS.get(entity.get("device_class") or "")
            if not kind or entity.get("domain") != "sensor" or entity.get("hidden") or entity.get("disabled"):
                continue
            value = _value(brain.states.get(eid) or {})
            if value is not None:
                rooms.setdefault(aid, {}).setdefault(kind, value)
    return rooms


def _advice(values: dict) -> tuple[str, int]:
    co2, hum = values.get("co2"), values.get("hum")
    if co2 is not None and co2 >= CO2_BAD:
        return "ventilate", 2
    if hum is not None and hum >= WET:
        return "dry", 2
    if co2 is not None and co2 >= CO2_STALE:
        return "ventilate", 1
    if hum is not None and hum >= DAMP:
        return "dry", 1
    if hum is not None and hum <= DRY:
        return "humidify", 1
    return "", 0


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for aid, values in _readings(brain).items():
        advice, weight = _advice(values)
        rows.append({"area": str((brain.areas.get(aid) or {}).get("name") or aid)[:40], "advice": advice, "weight": weight,
                     **{k: round(v) if k == "co2" else round(v, 1) for k, v in values.items()}})
    if not any(r["weight"] for r in rows):
        return None
    rows.sort(key=lambda r: (-r["weight"], -(r.get("co2") or 0), r["area"]))
    return {"level": "bad" if rows[0]["weight"] > 1 else "stale", "rooms": rows[:MAX_ROOMS]}
