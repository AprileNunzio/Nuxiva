import time
from datetime import datetime

CRITICAL_DOMAINS = frozenset({"lock", "alarm_control_panel"})
CRITICAL_CLASSES = frozenset({"smoke", "gas", "carbon_monoxide", "moisture", "heat", "safety"})
WATCHED_DOMAINS = frozenset({"camera", "climate", "vacuum", "water_heater"}) | CRITICAL_DOMAINS
GRACE = 600.0
MAX_ITEMS = 8


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def kind(entity: dict) -> str:
    domain = entity.get("domain")
    if domain in CRITICAL_DOMAINS or (domain == "binary_sensor" and entity.get("device_class") in CRITICAL_CLASSES):
        return "critical"
    return "watched" if domain in WATCHED_DOMAINS else ""


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None) or not getattr(brain, "online", False):
        return None
    now = time.time()
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        group = kind(entity)
        if not group or entity.get("disabled") or entity.get("hidden") or state.get("state") != "unavailable":
            continue
        since = _stamp(state.get("lc"))
        if since is not None and now - since < GRACE:
            continue
        rows.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "domain": str(entity.get("domain"))[:24],
                     "class": str(entity.get("device_class") or "")[:24], "critical": group == "critical", "since": since})
    if not rows:
        return None
    rows.sort(key=lambda r: (not r["critical"], r["since"] or 0))
    return {"level": "critical" if rows[0]["critical"] else "watched", "items": rows[:MAX_ITEMS], "more": max(0, len(rows) - MAX_ITEMS)}
