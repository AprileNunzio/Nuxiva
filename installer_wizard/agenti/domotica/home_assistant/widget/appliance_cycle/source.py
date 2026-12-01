import time

RUN_WATTS = 15.0
PEAK_WATTS = 300.0
MIN_RUN = 600.0
SETTLE = 180.0
SHOW_DONE = 1800.0
SHOW_RUN = 120.0
MAX_ITEMS = 6
UNITS = {"w": 1.0, "kw": 1000.0}

_tracks: dict[str, dict] = {}


def _watts(entity: dict, state: dict) -> float | None:
    attrs = state.get("attrs") or {}
    if entity.get("domain") != "sensor" or (entity.get("device_class") or attrs.get("device_class")) != "power":
        return None
    scale = UNITS.get(str(attrs.get("unit_of_measurement") or "").strip().lower())
    try:
        value = float(state.get("state")) * scale if scale else None
    except (TypeError, ValueError):
        return None
    return value if value is not None and 0 <= value <= 30000 else None


def step(track: dict, watts: float, now: float) -> dict:
    if watts >= RUN_WATTS:
        if track.get("start") is None:
            track.update(start=now, peak=watts, done=None)
        track["peak"] = max(track.get("peak") or 0.0, watts)
        track["low"] = None
    elif track.get("start") is not None:
        track["low"] = now if track.get("low") is None else track["low"]
        if now - track["low"] >= SETTLE:
            if track["low"] - track["start"] >= MIN_RUN and track["peak"] >= PEAK_WATTS:
                track["done"] = track["low"]
                track["ran"] = track["low"] - track["start"]
            track.update(start=None, low=None, peak=0.0)
    track["watts"] = watts
    return track


def phase(track: dict, now: float) -> str:
    if track.get("start") is not None and track.get("peak", 0) >= PEAK_WATTS and now - track["start"] >= SHOW_RUN:
        return "running"
    if track.get("done") is not None and now - track["done"] <= SHOW_DONE:
        return "done"
    return ""


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    now = time.time()
    areas = {eid: str((brain.areas.get(aid) or {}).get("name") or "")[:40] for aid, ids in brain.area_entities.items() for eid in ids}
    items = []
    for eid, entity in brain.entities.items():
        watts = _watts(entity, brain.states.get(eid) or {}) if not entity.get("disabled") else None
        if watts is None:
            continue
        track = step(_tracks.setdefault(eid, {}), watts, now)
        state = phase(track, now)
        if state:
            items.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "area": areas.get(eid, ""), "state": state,
                          "start": track.get("start"), "done": track.get("done"), "ran": round(track.get("ran") or 0),
                          "watts": round(watts), "peak": round(track.get("peak") or 0)})
    if not items:
        return None
    items.sort(key=lambda x: (x["state"] != "done", -(x["done"] or 0), x["start"] or 0))
    return {"level": "done" if items[0]["state"] == "done" else "running", "items": items[:MAX_ITEMS]}
