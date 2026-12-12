import json
import os
import re

from config import STATE_DIR

FILE = STATE_DIR / "cameras" / "options.json"
SOURCE_RE = re.compile(r"^[wci]-[0-9a-f]{8}$")
ROTATIONS = (0, 90, 180, 270)
FILTERS = {90: ["transpose=1"], 180: ["hflip", "vflip"], 270: ["transpose=2"]}
WIDTHS = (0, 320, 480, 640, 960, 1280, 1920)
MAX_CONTROLS = 24
MAX_MASKS = 16
DETECTORS = ("motion", "person", "face", "vehicle", "plate", "animal", "package", "object", "sound", "fall", "cry", "covered", "visitor", "parked")
RECORD_MODES = ("events", "continuous")
BUFFERS = (15, 30, 60, 120, 240, 720)
DEFAULTS = {"alias": "", "room": "", "rotate": 0, "mirror": False, "fps": 0, "width": 0, "motion": True, "sensitivity": 5, "photo_on_motion": False,
            "hidden": False, "favorite": False, "order": 0, "controls": {}, "visitor_zone": [], "gate_zone": [], "auto_widget": True, "diary": True, "privacy_masks": [], "listen": True,
            "record_mode": "events", "buffer_min": 120, "audio_transcript": True, "detectors": list(DETECTORS)}


def text(value, limit: int) -> str:
    return " ".join(str(value or "").split())[:limit]


def whole(value, low: int, high: int, default: int) -> int:
    try:
        return max(low, min(high, int(value)))
    except (TypeError, ValueError):
        return default


def controls_of(value, base: dict) -> dict:
    if not isinstance(value, dict):
        return dict(base)
    clean = {}
    for key, number in value.items():
        if re.fullmatch(r"[a-z0-9_]{2,48}", str(key)) and isinstance(number, int) and not isinstance(number, bool):
            clean[str(key)] = max(-1_000_000, min(1_000_000, number))
    return dict(list(clean.items())[:MAX_CONTROLS])


def zone_of(value, base: list) -> list:
    if value is None:
        return list(base)
    if not isinstance(value, list) or not 3 <= len(value) <= 32:
        return []
    points = []
    for item in value:
        if not isinstance(item, (list, tuple)) or len(item) != 2:
            return []
        try:
            x, y = float(item[0]), float(item[1])
        except (TypeError, ValueError):
            return []
        if not (0.0 <= x <= 1.0 and 0.0 <= y <= 1.0):
            return []
        points.append([round(x, 4), round(y, 4)])
    return points


def masks_of(value, base: list) -> list:
    if value is None:
        return list(base)
    if not isinstance(value, list) or len(value) > MAX_MASKS:
        return []
    out = []
    for item in value:
        if not isinstance(item, (list, tuple)) or len(item) != 4:
            return []
        try:
            x, y, w, h = (float(v) for v in item)
        except (TypeError, ValueError):
            return []
        if w <= 0 or h <= 0 or x < 0 or y < 0 or x + w > 1.0001 or y + h > 1.0001:
            return []
        out.append([round(x, 3), round(y, 3), round(w, 3), round(h, 3)])
    return out


def detectors_of(value, base: list) -> list:
    if value is None:
        return list(base)
    if not isinstance(value, list):
        return list(base)
    return [d for d in DETECTORS if d in value]


def validate(body: dict, base: dict | None = None) -> dict:
    base = {**DEFAULTS, **(base or {})}
    rotate = whole(body.get("rotate", base["rotate"]), 0, 270, 0)
    width = whole(body.get("width", base["width"]), 0, 1920, 0)
    fps = whole(body.get("fps", base["fps"]), 0, 25, 0)
    return {"alias": text(body.get("alias", base["alias"]), 40), "room": text(body.get("room", base["room"]), 40),
            "rotate": rotate if rotate in ROTATIONS else 0, "mirror": bool(body.get("mirror", base["mirror"])),
            "fps": fps if fps == 0 or fps >= 2 else 2, "width": width if width in WIDTHS else 0,
            "motion": bool(body.get("motion", base["motion"])), "sensitivity": whole(body.get("sensitivity", base["sensitivity"]), 1, 10, 5),
            "photo_on_motion": bool(body.get("photo_on_motion", base["photo_on_motion"])),
            "hidden": bool(body.get("hidden", base["hidden"])), "favorite": bool(body.get("favorite", base["favorite"])),
            "order": whole(body.get("order", base["order"]), 0, 999, 0), "controls": controls_of(body.get("controls"), base["controls"]),
            "visitor_zone": zone_of(body.get("visitor_zone"), base["visitor_zone"]), "gate_zone": zone_of(body.get("gate_zone"), base["gate_zone"]),
            "auto_widget": bool(body.get("auto_widget", base["auto_widget"])), "diary": bool(body.get("diary", base["diary"])),
            "privacy_masks": masks_of(body.get("privacy_masks"), base["privacy_masks"]), "listen": bool(body.get("listen", base["listen"])),
            "record_mode": body.get("record_mode", base["record_mode"]) if body.get("record_mode", base["record_mode"]) in RECORD_MODES else "events",
            "buffer_min": whole(body.get("buffer_min", base["buffer_min"]), 15, 720, 120),
            "audio_transcript": bool(body.get("audio_transcript", base["audio_transcript"])),
            "detectors": detectors_of(body.get("detectors"), base["detectors"])}


def read() -> dict:
    try:
        raw = json.loads(FILE.read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}
    return {k: validate(v, {}) for k, v in raw.items() if SOURCE_RE.match(k) and isinstance(v, dict)} if isinstance(raw, dict) else {}


def write(data: dict) -> None:
    FILE.parent.mkdir(parents=True, exist_ok=True)
    tmp = FILE.with_suffix(".tmp")
    tmp.write_text(json.dumps(data), encoding="utf-8")
    os.chmod(tmp, 0o600)
    os.replace(tmp, FILE)


def get(source_id: str) -> dict:
    return read().get(source_id) or dict(DEFAULTS)


def put(source_id: str, body: dict) -> dict:
    if not SOURCE_RE.match(source_id):
        raise ValueError("Sorgente non valida")
    data = read()
    data[source_id] = validate(body, data.get(source_id))
    write(data)
    return data[source_id]


def forget(source_id: str) -> None:
    data = read()
    if data.pop(source_id, None) is not None:
        write(data)


def filters(opts: dict) -> list[str]:
    return [*FILTERS.get(opts.get("rotate", 0), []), *(["hflip"] if opts.get("mirror") else [])]
