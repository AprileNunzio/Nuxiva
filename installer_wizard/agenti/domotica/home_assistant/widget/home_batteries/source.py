LOW = 20
CRITICAL = 8
MAX_ITEMS = 10


def _pct(state: dict) -> float | None:
    try:
        value = float(state.get("state"))
    except (TypeError, ValueError):
        return None
    return value if 0 <= value <= 100 else None


def _areas(brain) -> dict:
    return {eid: str((brain.areas.get(aid) or {}).get("name") or "")[:40] for aid, ids in brain.area_entities.items() for eid in ids}


def _reading(eid: str, entity: dict, state: dict) -> tuple[bool, float | None] | None:
    if entity.get("hidden") or entity.get("disabled") or entity.get("device_class") != "battery":
        return None
    if entity.get("domain") == "binary_sensor":
        return (state.get("state") == "on", None) if state.get("state") in ("on", "off") else None
    if entity.get("domain") != "sensor":
        return None
    pct = _pct(state)
    return None if pct is None else (pct <= LOW, pct)


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    areas = _areas(brain)
    low, fine = [], 0
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid)
        reading = _reading(eid, entity, state) if state else None
        if reading is None:
            continue
        weak, pct = reading
        if not weak:
            fine += 1
            continue
        low.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "area": areas.get(eid, ""),
                    "pct": None if pct is None else round(pct)})
    if not low:
        return None
    low.sort(key=lambda b: (b["pct"] if b["pct"] is not None else -1, b["name"]))
    critical = any(b["pct"] is None or b["pct"] <= CRITICAL for b in low)
    return {"level": "critical" if critical else "low", "items": low[:MAX_ITEMS], "more": max(0, len(low) - MAX_ITEMS), "fine": fine}
