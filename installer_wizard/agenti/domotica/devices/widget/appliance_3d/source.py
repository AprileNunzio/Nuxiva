import re

NAME = re.compile(r"lavatric|washer|washing|waschmasch|lave.?linge|lavadora", re.I)
KINDS = ("sensor.", "binary_sensor.", "select.", "input_select.", "input_boolean.")
SIDE = re.compile(r"cloud|connect|conness|online|reachab|update|firmware|signal|rssi|wifi|batter", re.I)
SIDE_CLASSES = ("connectivity", "update", "problem", "battery", "signal_strength", "power", "energy", "voltage", "current")
STATES = (
    ("blocked", re.compile(r"error|fault|locked|blocked|door|unbalanc|guasto|errore|blocc|allarme", re.I)),
    ("spin", re.compile(r"spin|centrifug|essor", re.I)),
    ("running", re.compile(r"run|wash|rins|fill|lavagg|ammollo|risciacqu|in_funzione|working", re.I)),
    ("done", re.compile(r"finish|end|done|complete|termin|fine|pronto", re.I)),
)


def _state(raw: str) -> str:
    for name, pattern in STATES:
        if pattern.search(raw):
            return name
    return "idle"


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    for eid, entity in brain.entities.items():
        if not eid.startswith(KINDS) or entity.get("hidden") or entity.get("disabled"):
            continue
        label = f"{eid} {entity.get('name') or ''}"
        if not NAME.search(label) or SIDE.search(label) or entity.get("entity_category"):
            continue
        state = brain.states.get(eid) or {}
        attrs = state.get("attrs") or {}
        kind = str(attrs.get("device_class") or "")
        if kind in SIDE_CLASSES:
            continue
        raw = str(state.get("state") or "")
        mode = "running" if kind == "running" and raw == "on" else _state(raw)
        if mode == "idle":
            continue
        left = attrs.get("remaining_time") or attrs.get("remaining_minutes") or attrs.get("time_remaining")
        out = {"state": mode, "name": str(entity.get("name") or eid)[:40]}
        if isinstance(left, (int, float)) and not isinstance(left, bool) and left >= 0:
            out["remaining_min"] = left
        return out
    return None
