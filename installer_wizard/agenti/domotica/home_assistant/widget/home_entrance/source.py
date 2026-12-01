from datetime import datetime

OPENING = frozenset({"door", "window", "opening", "garage_door"})
GATES = frozenset({"garage", "gate", "door"})
UNLOCKED = frozenset({"unlocked", "open", "jammed", "unlocking", "opening"})
NIGHT = (22, 6)
MAX_ITEMS = 12


def _night(hour: int) -> bool:
    return hour >= NIGHT[0] or hour < NIGHT[1]


def _row(brain, eid: str, kind: str) -> dict:
    e, st = brain.entities[eid], brain.states[eid]
    return {"id": eid, "name": str(e.get("name") or eid)[:40], "kind": kind, "since": st.get("lc"),
            "area": str((brain.areas.get(e.get("area_id") or "") or {}).get("name") or "")[:40],
            "can_lock": kind == "lock" and bool(e.get("controllable")) and st.get("state") != "jammed", "jammed": st.get("state") == "jammed"}


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for eid, e in brain.entities.items():
        st = brain.states.get(eid)
        if not st or e.get("disabled") or e.get("hidden"):
            continue
        dc = e.get("device_class") or (st.get("attrs") or {}).get("device_class") or ""
        if e.get("domain") == "binary_sensor" and dc in OPENING and st.get("state") == "on":
            rows.append(_row(brain, eid, "window" if dc == "window" else "garage" if dc == "garage_door" else "door"))
        elif e.get("domain") == "lock" and st.get("state") in UNLOCKED:
            rows.append(_row(brain, eid, "lock"))
        elif e.get("domain") == "cover" and dc in GATES and st.get("state") in ("open", "opening"):
            rows.append(_row(brain, eid, "garage"))
    if not rows:
        return None
    people = brain.people_home()
    nobody = bool(people) and not any(p["home"] for p in people)
    alert = nobody or _night(datetime.now().hour) or any(r["jammed"] for r in rows)
    rows.sort(key=lambda r: (r["kind"] != "lock", r["since"] or 0))
    return {"level": "alert" if alert else "info", "nobody": nobody, "items": rows[:MAX_ITEMS]}
