MAX_ITEMS = 6


def _pct(state: dict) -> int | None:
    try:
        value = float(state.get("state"))
    except (TypeError, ValueError):
        return None
    return round(value) if 0 <= value <= 100 else None


def _battery_of(brain, device_id: str) -> int | None:
    for eid in (brain.devices.get(device_id) or {}).get("entities") or []:
        entity = brain.entities.get(eid) or {}
        if entity.get("domain") == "sensor" and entity.get("device_class") == "battery":
            pct = _pct(brain.states.get(eid) or {})
            if pct is not None:
                return pct
    return None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        kind = entity.get("device_class") or (state.get("attrs") or {}).get("device_class")
        if entity.get("domain") != "binary_sensor" or kind != "battery_charging" or entity.get("disabled") or state.get("state") != "on":
            continue
        device = brain.devices.get(entity.get("device_id") or "") or {}
        rows.append({"id": eid[:90], "name": str(device.get("name_by_user") or device.get("name") or entity.get("name") or eid)[:40],
                     "pct": _battery_of(brain, entity.get("device_id") or ""), "since": state.get("lc")})
    if not rows:
        return None
    rows.sort(key=lambda r: (r["pct"] is None, r["pct"] or 0))
    full = all(r["pct"] is not None and r["pct"] >= 100 for r in rows)
    return {"level": "full" if full else "charging", "items": rows[:MAX_ITEMS]}
