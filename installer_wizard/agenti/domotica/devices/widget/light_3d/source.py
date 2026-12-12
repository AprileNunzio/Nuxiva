def _color(attrs: dict) -> str:
    rgb = attrs.get("rgb_color")
    if isinstance(rgb, (list, tuple)) and len(rgb) == 3 and all(isinstance(v, (int, float)) and 0 <= v <= 255 for v in rgb):
        return "#%02x%02x%02x" % tuple(int(v) for v in rgb)
    return ""


def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    lit = []
    for eid, entity in brain.entities.items():
        state = brain.states.get(eid) or {}
        if eid.startswith("light.") and state.get("state") == "on" and not entity.get("hidden") and not entity.get("disabled"):
            attrs = state.get("attrs") or {}
            level = attrs.get("brightness")
            lit.append({"on": True, "name": str(entity.get("name") or eid)[:40], "color": _color(attrs),
                        "level": round(level / 2.55) if isinstance(level, (int, float)) and not isinstance(level, bool) else 100})
    if not lit:
        return None
    lit.sort(key=lambda x: (-x["level"], x["name"]))
    return lit[0]
