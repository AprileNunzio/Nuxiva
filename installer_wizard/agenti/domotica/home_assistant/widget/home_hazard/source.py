HAZARDS = {"smoke": 4, "carbon_monoxide": 4, "gas": 4, "heat": 3, "moisture": 2, "safety": 1, "problem": 1}
MAX_ITEMS = 8


def _area(brain, eid: str, entity: dict) -> str:
    aid = entity.get("area_id") or next((a for a, ids in brain.area_entities.items() if eid in ids), "")
    return str((brain.areas.get(aid) or {}).get("name") or "")[:40]


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid)
        if not state or entity.get("domain") != "binary_sensor" or entity.get("disabled") or state.get("state") != "on":
            continue
        kind = entity.get("device_class") or (state.get("attrs") or {}).get("device_class") or ""
        if kind in HAZARDS:
            rows.append({"id": eid[:90], "kind": kind, "name": str(entity.get("name") or eid)[:40], "area": _area(brain, eid, entity),
                         "since": state.get("lc"), "weight": HAZARDS[kind]})
    if not rows:
        return None
    rows.sort(key=lambda r: (-r["weight"], r["name"]))
    return {"level": "danger" if rows[0]["weight"] >= 2 else "check", "items": rows[:MAX_ITEMS]}
