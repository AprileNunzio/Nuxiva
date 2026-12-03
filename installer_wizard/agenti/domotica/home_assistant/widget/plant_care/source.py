import re

ISSUES = frozenset({"moisture", "conductivity", "temperature", "brightness", "illuminance", "humidity", "dli"})
DIRECTIONS = frozenset({"low", "high"})
MAX_ITEMS = 6


def problems(text) -> list[dict]:
    out = []
    for part in re.split(r"[,;]", str(text or "").lower()):
        words = part.split()
        kind = next((w for w in words if w in ISSUES), None)
        way = next((w for w in words if w in DIRECTIONS), None)
        if kind and way:
            out.append({"kind": "brightness" if kind in ("illuminance", "dli") else kind, "way": way})
    return out[:4]


def _number(value) -> float | None:
    try:
        return round(float(value), 1)
    except (TypeError, ValueError):
        return None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if entity.get("domain") != "plant" or entity.get("disabled") or state.get("state") != "problem":
            continue
        attrs = state.get("attrs") or {}
        found = problems(attrs.get("problem"))
        rows.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "issues": found, "moisture": _number(attrs.get("moisture")),
                     "since": state.get("lc")})
    if not rows:
        return None
    rows.sort(key=lambda r: (not any(i["kind"] == "moisture" and i["way"] == "low" for i in r["issues"]), r["name"]))
    thirsty = any(i["kind"] == "moisture" and i["way"] == "low" for i in rows[0]["issues"])
    return {"level": "thirsty" if thirsty else "care", "items": rows[:MAX_ITEMS]}
