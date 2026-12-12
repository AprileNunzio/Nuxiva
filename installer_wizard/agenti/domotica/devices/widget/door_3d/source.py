def source() -> dict | None:
    from agenti.home_assistant import home
    brain = home.brain
    if not getattr(brain, "entities", None):
        return None
    for eid, entity in brain.entities.items():
        state = str((brain.states.get(eid) or {}).get("state") or "")
        if not eid.startswith("lock.") or entity.get("hidden") or entity.get("disabled"):
            continue
        if state in ("locked", "unlocked", "open", "jammed"):
            return {"locked": state == "locked", "name": str(entity.get("name") or eid)[:40]}
    return None
