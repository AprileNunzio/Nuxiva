import time
from datetime import datetime

FRESH = 3 * 86400
MAX_ITEMS = 6


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    now = time.time()
    rows, older = [], 0
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if entity.get("domain") != "update" or entity.get("disabled") or state.get("state") != "on":
            continue
        since = _stamp(state.get("lc"))
        if since is not None and now - since > FRESH:
            older += 1
            continue
        attrs = state.get("attrs") or {}
        rows.append({"id": eid[:90], "name": str(attrs.get("title") or entity.get("name") or eid)[:48],
                     "installed": str(attrs.get("installed_version") or "")[:24], "latest": str(attrs.get("latest_version") or "")[:24],
                     "progress": attrs.get("in_progress") is True, "since": since})
    if not rows:
        return None
    rows.sort(key=lambda r: -(r["since"] or 0))
    return {"items": rows[:MAX_ITEMS], "more": max(0, len(rows) - MAX_ITEMS), "older": older}
