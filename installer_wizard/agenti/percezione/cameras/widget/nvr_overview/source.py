MAX_CAMERAS = 8
MAX_EVENTS = 3


def _cameras() -> list[dict]:
    from agenti.cameras import nvr_engine
    rows = nvr_engine.overview()
    return [{"id": str(c["id"])[:64], "name": str(c["name"])[:60], "recording": bool(c["recording"]), "engine": str(c["engine"])[:20]}
            for c in rows["cameras"]][:MAX_CAMERAS]


def _events() -> list[dict]:
    from agenti.cameras import events
    return [{"at": e["at"], "text": str(e["text"])[:140]} for e in events.recent(MAX_EVENTS)]


def _free_gb() -> int:
    from agenti.cameras import nvr_engine
    return int(nvr_engine.hardware().get("plan", {}).get("storage_free_mb", 0)) // 1024


def source() -> dict | None:
    cams = _cameras()
    if not cams:
        return None
    return {"cameras": cams, "events": _events(), "free_gb": _free_gb(), "recording": sum(1 for c in cams if c["recording"])}
