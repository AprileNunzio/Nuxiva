import time
from datetime import datetime

AWAY_FOR = 600.0
KINDS = {"light": ("on",), "media_player": ("on", "playing", "paused", "idle"), "fan": ("on",), "climate": ("heat", "cool", "heat_cool", "dry", "fan_only")}
MAX_ITEMS = 10


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def away_since(people: list[dict]) -> float | None:
    if not people or any(p.get("home") for p in people):
        return None
    stamps = [s for p in people if (s := _stamp(p.get("since"))) is not None]
    return max(stamps) if stamps else None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    left = away_since(brain.people_home())
    if left is None or time.time() - left < AWAY_FOR:
        return None
    items = []
    for eid, entity in brain.entities.items():
        domain = entity.get("domain")
        state = (brain.states.get(eid) or {}).get("state")
        if domain in KINDS and state in KINDS[domain] and not entity.get("disabled") and not entity.get("hidden"):
            items.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "kind": domain, "can_off": bool(entity.get("controllable"))})
    if not items:
        return None
    items.sort(key=lambda x: (list(KINDS).index(x["kind"]), x["name"]))
    return {"level": "away", "left": round(left, 1), "items": items[:MAX_ITEMS], "more": max(0, len(items) - MAX_ITEMS)}
