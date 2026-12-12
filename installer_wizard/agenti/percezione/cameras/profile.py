from agenti.cameras import events, live, nvr_engine, options, unified
from agenti.cameras.cameras import cameras

OPTION_KEYS = ("alias", "room", "rotate", "mirror", "fps", "width", "motion", "sensitivity", "photo_on_motion", "hidden", "favorite",
               "auto_widget", "diary", "listen", "record_mode", "buffer_min", "audio_transcript", "detectors", "visitor_zone", "gate_zone",
               "privacy_masks")
RECORD_KEYS = unified.RECORD_KEYS


def audio_state(cam: dict | None) -> dict:
    if not cam:
        return {"available": False, "record": False, "allowed": False, "private": False, "reason": ""}
    from agenti.nvr.privacy import camera_audio
    from agenti.nvr.service import nvr
    view = camera_audio(cam, nvr.settings)
    return {"available": True, "record": bool(view["opted_in"]), "allowed": bool(view["allowed"]), "private": bool(view["private"]),
            "reason": str(view["reason"])}


def engine_state(cam: dict | None) -> dict:
    if not cam:
        return {"engine": "none", "state": "idle"}
    status = nvr_engine.status()
    return {"engine": "nvrd" if nvr_engine.enabled() else "legacy", "state": status["cameras"].get(cam["id"], {}).get("state", "idle"),
            "running": status["running"]}


def read(source_id: str) -> dict:
    row = live.find(source_id)
    if row is None:
        raise KeyError(source_id)
    cam = unified.registry_of(row)
    opts = options.get(source_id)
    return {"id": row["id"], "name": row["name"], "kind": row["kind"], "room": opts["room"] or (cam or {}).get("room", ""),
            "options": {k: v for k, v in opts.items() if k != "controls"}, "record": unified.record_view(cam, row),
            "audio": audio_state(cam), "engine": engine_state(cam), "ptz": row["kind"] == "ip",
            "choices": {"retentions": list(cameras.listing()["retentions"]), "buffers": list(options.BUFFERS), "modes": list(options.RECORD_MODES),
                        "detectors": list(options.DETECTORS), "event_days": list(nvr_engine.EVENT_DAYS)},
            "recent": [e for e in events.recent(20, source_id)]}


def set_audio(cam: dict, record: bool) -> None:
    from agenti.nvr.service import nvr
    current = set(nvr.settings.get("audio_cameras", []))
    current.add(cam["id"]) if record else current.discard(cam["id"])
    nvr.update_settings({"audio_cameras": sorted(current)})


def write(source_id: str, body: dict) -> dict:
    row = live.find(source_id)
    if row is None:
        raise KeyError(source_id)
    values = body.get("options")
    if isinstance(values, dict):
        options.put(source_id, {k: values[k] for k in OPTION_KEYS if k in values})
    record = body.get("record")
    if isinstance(record, dict) and any(k in record for k in RECORD_KEYS):
        unified.set_record(source_id, record)
    audio = body.get("audio")
    if isinstance(audio, dict) and "record" in audio:
        cam = unified.registry_of(row)
        if cam is None:
            raise ValueError("cam.profile.no_registry")
        set_audio(cam, bool(audio["record"]))
    return read(source_id)
