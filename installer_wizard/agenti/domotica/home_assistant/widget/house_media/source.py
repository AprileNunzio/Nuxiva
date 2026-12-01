MAX_ITEMS = 4


def _text(attrs: dict, key: str, size: int) -> str:
    value = attrs.get(key)
    return str(value)[:size] if isinstance(value, (str, int)) and not isinstance(value, bool) else ""


def _volume(attrs: dict) -> int | None:
    value = attrs.get("volume_level")
    return round(value * 100) if isinstance(value, (int, float)) and not isinstance(value, bool) and 0 <= value <= 1 else None


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    areas = {eid: str((brain.areas.get(aid) or {}).get("name") or "")[:40] for aid, ids in brain.area_entities.items() for eid in ids}
    rows = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if entity.get("domain") != "media_player" or entity.get("disabled") or entity.get("hidden") or state.get("state") != "playing":
            continue
        attrs = state.get("attrs") or {}
        rows.append({"id": eid[:90], "name": str(entity.get("name") or eid)[:40], "area": areas.get(eid, ""),
                     "title": _text(attrs, "media_title", 80), "artist": _text(attrs, "media_artist", 60) or _text(attrs, "media_series_title", 60),
                     "app": _text(attrs, "app_name", 30), "kind": _text(attrs, "media_content_type", 20), "volume": _volume(attrs),
                     "muted": attrs.get("is_volume_muted") is True, "can_pause": bool(entity.get("controllable"))})
    if not rows:
        return None
    rows.sort(key=lambda r: (not r["title"], r["area"], r["name"]))
    return {"items": rows[:MAX_ITEMS], "more": max(0, len(rows) - MAX_ITEMS)}
