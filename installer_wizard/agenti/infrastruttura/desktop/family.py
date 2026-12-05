import math
import re
import time
from datetime import datetime

MAX_ROWS = 8
SUPPLY = re.compile(r"\b(?:rete|mains|grid|blackout|outage|alimentazione|ups|gruppo di continuit\w*|interruzione|"
                    r"suministro|red el[eé]ctrica|secteur|coupure)\b", re.I)
KINDS = frozenset({"range", "on", "state"})
FAHRENHEIT = frozenset({"°F", "℉"})


def _stamp(value) -> float | None:
    if isinstance(value, (int, float)) and not isinstance(value, bool):
        return float(value)
    try:
        return datetime.fromisoformat(str(value)).timestamp()
    except ValueError:
        return None


def _float(value) -> float | None:
    if isinstance(value, bool):
        return None
    try:
        number = float(value)
    except (TypeError, ValueError):
        return None
    return number if math.isfinite(number) else None


def _class(entity: dict, state: dict) -> str:
    return str(entity.get("device_class") or (state.get("attrs") or {}).get("device_class") or "")


def _areas(brain) -> dict:
    return {eid: str((brain.areas.get(aid) or {}).get("name") or "")[:40] for aid, ids in brain.area_entities.items() for eid in ids}


def _usable(entity: dict) -> bool:
    # Configuration entities are settings (a limit, a threshold), not readings of the house.
    return not entity.get("disabled") and not entity.get("hidden") and entity.get("category") != "config"


def _matches(spec: dict, entity: dict, state: dict) -> bool:
    if entity.get("domain") != spec["domain"] or not _usable(entity):
        return False
    skip = spec.get("skip")
    if skip and re.search(skip, f"{entity.get('name') or ''} {entity.get('entity_id') or ''}", re.I):
        return False
    classes = spec.get("classes")
    return not classes or _class(entity, state) in classes


def _supply(brain, eid: str, entity: dict) -> bool:
    """A power sensor that reports a missing supply, not an appliance that is simply off.

    A mains-powered smart plug that still talks to us has power by definition: its "power"
    sensor only says whether the appliance is running. A real supply sensor either says so in
    its name or runs on a battery, so it can report when the mains are gone.
    """
    if SUPPLY.search(f"{entity.get('name') or ''} {eid}"):
        return True
    device = entity.get("device_id")
    if not device:
        return False
    return any(other.get("device_id") == device and _class(other, brain.states.get(oid) or {}) == "battery"
               for oid, other in brain.entities.items() if oid != eid)


def _reading(spec: dict, state: dict) -> tuple[float, str] | None:
    attrs = state.get("attrs") or {}
    raw = attrs.get(spec["attr"]) if spec.get("attr") else state.get("state")
    value = _float(raw)
    if value is None:
        return None
    unit = str(attrs.get("unit_of_measurement") or "").strip() if not spec.get("attr") else ""
    if unit in FAHRENHEIT:
        return round((value - 32) * 5 / 9, 2), "°C"
    units = spec.get("units")
    if units:
        factor = units.get(unit)
        if factor is None:
            return None
        return round(value * factor, 3), spec.get("unit", "")
    return value, spec.get("unit") or unit


def _verdict(spec: dict, value: float) -> tuple[str, bool]:
    for key, side, critical in (("crit_high", "high", True), ("crit_low", "low", True), ("high", "high", False), ("low", "low", False)):
        limit = spec.get(key)
        if limit is None:
            continue
        if (side == "high" and value >= limit) or (side == "low" and value <= limit):
            return side, critical
    return "", False


def _row(areas: dict, eid: str, entity: dict, state: dict, extra: dict) -> dict:
    return {"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "area": areas.get(eid, ""), "since": _stamp(state.get("lc")), **extra}


def _range(brain, spec: dict, areas: dict) -> list[dict]:
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if not _matches(spec, entity, state):
            continue
        reading = _reading(spec, state)
        if reading is None:
            continue
        side, critical = _verdict(spec, reading[0])
        if side:
            rows.append(_row(areas, eid, entity, state, {"value": round(reading[0], 1), "unit": str(reading[1])[:12], "side": side, "critical": critical}))
    rows.sort(key=lambda r: (not r["critical"], -abs(r["value"])))
    return rows


def _switched(brain, spec: dict, areas: dict, wanted: frozenset, critical_states: frozenset) -> list[dict]:
    now = time.time()
    grace = float(spec.get("grace") or 0)
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if not _matches(spec, entity, state) or state.get("state") not in wanted:
            continue
        if spec.get("supply") and not _supply(brain, eid, entity):
            continue
        since = _stamp(state.get("lc"))
        if grace and since is not None and now - since < grace:
            continue
        critical = bool(spec.get("critical")) or state.get("state") in critical_states
        rows.append(_row(areas, eid, entity, state, {"state": str(state.get("state"))[:24], "critical": critical, "class": _class(entity, state)[:24]}))
    rows.sort(key=lambda r: (not r["critical"], r["since"] or 0))
    return rows


def build(spec: dict):
    if spec.get("kind") not in KINDS:
        raise ValueError(spec.get("kind"))
    wanted = frozenset(spec.get("states") or ("on",))
    critical_states = frozenset(spec.get("critical_states") or ())
    spec = {"domain": "binary_sensor" if spec["kind"] == "on" else spec.get("domain", "sensor"), **spec}

    def source() -> dict | None:
        from agenti.home_assistant import home
        brain = home.brain
        if not getattr(brain, "entities", None):
            return None
        areas = _areas(brain)
        rows = _range(brain, spec, areas) if spec["kind"] == "range" else _switched(brain, spec, areas, wanted, critical_states)
        if not rows:
            return None
        return {"level": "alert" if any(r["critical"] for r in rows) else "watch", "kind": spec["kind"], "items": rows[:MAX_ROWS],
                "more": max(0, len(rows) - MAX_ROWS)}

    return source
